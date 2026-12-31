---
título: Casos de uso implementados
resumo: O catálogo dos casos de uso do Taba que têm ao menos um teste que os cita, por área, com o caso, o nível e os testes que o provam.
tipo: referência
status: estável
verificado-em: 2026-12-31
fontes: [crates/taba-node/tests, crates/taba-node/src, connectors/rust, connectors/csharp, connectors/terraform]
---

# Casos de uso implementados

> **Mantido à mão.** Cada cartão traz o caso, o nível e os testes que o citam (as linhas `/// UC: UC-XXX-NNN` do código). Formato dos códigos e regra de cobertura: [26-casos-de-uso.md](26-casos-de-uso.md). Os casos **sem teste** estão em [26b-casos-de-uso-planejados.md](26b-casos-de-uso-planejados.md).

**Placar (2026-10-15, commit 56121c9, mais 15 casos do trabalho de servidor para a TUI):** **818** de **909** casos têm ao menos um teste (90.0%); **91** não têm; **42** estão retirados (o código não é reaproveitado).

Nível: **U** unitário, **I** um nó real, **C** cluster simulado, **K** conector. Cada caso é um bloco: o **código** no cabeçalho; abaixo, **Caso** (a situação), **Então** (o resultado esperado), **Nível** e **Testes** (`arquivo::função`, relativo a `crates/taba-node`, ou à raiz do repositório para os conectores).

## Cobertura por área

| Área | Assunto | Com teste | Sem teste |
|---|---|---:|---:|
| `TOP` | Tópicos: criar, listar, ler, alterar e remover | 46 | 3 |
| `MSG` | Publicação e o corpo da mensagem | 22 | 1 |
| `CNS` | Consumo (`GET`), long polling e `autoCreate` | 39 | 1 |
| `ACK` | Confirmação do consumo | 14 | 0 |
| `VIS` | Alteração da invisibilidade | 11 | 2 |
| `RET` | Expiração (`ttl`), limite de entregas e dead-letter | 18 | 2 |
| `DST` | Tópico Distribuidor | 17 | 1 |
| `VOL` | Fila volátil e nó gestor | 23 | 0 |
| `FIF` | Fila FIFO | 54 | 0 |
| `GRP` | Grupos de mensagens e entrega justa | 17 | 0 |
| `AUT` | Autenticação e tokens de acesso | 34 | 5 |
| `LIM` | Rate limit e IP do cliente | 13 | 2 |
| `PAG` | Paginação | 8 | 1 |
| `CNV` | Convenções comuns da API (formato, cabeçalhos, erros, status) | 14 | 3 |
| `CNT` | Conectores | 50 | 0 |
| `CLI` | O `taba-cli`, a linha de comando do cliente | 58 | 0 |
| `ESC` | Escrita: registro + commit, quórum, rollback, teto de commit | 32 | 9 |
| `ANE` | Anel de hash, blocos e papéis | 8 | 4 |
| `DEF` | Definição de tópicos e de tokens replicada no cluster | 26 | 8 |
| `ENT` | Entrega no dono: lista de prontos, `take`, long polling | 18 | 13 |
| `CAN` | Canal permanente entre nós e filas de sinais | 28 | 0 |
| `INV` | Invisibilidade no dono e nas réplicas | 26 | 6 |
| `ARM` | Armazenamento: memória, overflow, SQLite, integridade | 24 | 5 |
| `ING` | Entrada de nó (bootstrap) | 33 | 4 |
| `FAL` | Detecção de falhas, votação de exclusão e saída por falha | 32 | 1 |
| `FRZ` | Período de freezing | 14 | 1 |
| `CNC` | Concorrência entre mudanças de membros | 12 | 3 |
| `SIN` | Sincronização distribuída de blocos | 31 | 1 |
| `STR` | Streams NDJSON entre nós | 8 | 7 |
| `RTN` | Retorno de nó excluído e recuperação de perdas | 45 | 0 |
| `FWD` | Repasse de chamadas de cliente | 5 | 7 |
| `DRN` | Parada e modo drain | 19 | 2 |
| `DEV` | Perfil de um nó (o antigo modo desenvolvimento) | 3 | 4 |
| `SEG` | Portas, TLS mútuo e certificados do cluster | 20 | 0 |
| `OPS` | Observabilidade (OpenTelemetry), estatísticas, métricas e saúde | 44 | 7 |
| `CLR` | Contrato das rotas do cluster (DTOs e regras comuns) | 10 | 2 |
| `CFG` | Configuração e validações de partida | 11 | 2 |
| `BKP` | Backup opcional em S3 | 46 | 0 |
| `CHS` | Caos com histórico verificado | 5 | 0 |
| `BNC` | Benchmark comparativo local (`bench/run.sh`) | 5 | 1 |
| `IAC` | Providers Terraform, OpenTofu e Pulumi | 29 | 7 |
| `LOG` | Streams: log particionado, offsets e grupos de consumidores | 56 | 0 |
| `TRX` | Transações | 24 | 0 |

## TOP: Tópicos: criar, listar, ler, alterar e remover

### UC-TOP-001

**Caso:** Criar uma fila (`type: queue`) com nome válido  
**Então:** `201`, `Location: /topics/{name}`, corpo `Topic` com `id` GUID v7, `createdAt`, `tags: {}`, `volatile: false`, `fifo: false` e `effective` com os padrões do cluster.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::creating_a_queue_returns_201_with_location_and_the_defaults`

---

### UC-TOP-002

**Caso:** Criar um distribuidor (`type: distributor`) com `prefixes`  
**Então:** `201`, e o `Topic` traz `prefixes` e não traz os campos de fila (`volatile`, `fifo`, `ttl`, `maxDeliveries`, `maxMessageBytes`, `effective`).  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::a_distributor_shows_prefixes_and_none_of_the_queue_fields`

---

### UC-TOP-003

**Caso:** Criar fila volátil (`volatile: true`) sem `idleTimeout`  
**Então:** vale o padrão de 600 s (`topics.volatile.idle-timeout.default`); com `idleTimeout` informado, vale o informado.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::volatile_fifo_and_own_limits_come_back_as_defined`

---

### UC-TOP-004

**Caso:** Criar fila FIFO (`fifo: true`) com `replication.factor` de pelo menos 2  
**Então:** `201` e `fifo: true` no `Topic`.  
**Nível:** I, C  
**Testes:**
  - `tests/topics.rs::volatile_fifo_and_own_limits_come_back_as_defined`

---

### UC-TOP-005

**Caso:** Criar fila com `ttl`, `maxDeliveries` e `maxMessageBytes` próprios  
**Então:** o `Topic` traz os valores definidos e `effective` os mesmos; sem eles, os três são `null` e `effective` traz os padrões (14 dias, 10, 5 MB).  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::volatile_fifo_and_own_limits_come_back_as_defined`

---

### UC-TOP-006

**Caso:** Toda fila criada ganha junto a fila `{nome}-dead-letter`, que aparece em `GET /topics` com `deadLetter: true` e `source`.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::every_queue_comes_with_a_read_only_dead_letter_in_the_listing`

---

### UC-TOP-007

**Caso:** Criar com tags válidas (até 20; chave de 1 a 64 e valor de 0 a 128 caracteres de `A-Za-z0-9_-.:`)  
**Então:** `201` e as tags voltam no `Topic`.  
**Nível:** I  
**Testes:**
  - `src/engine/topics/tests.rs::tags_at_the_limits_are_accepted_and_come_back_in_the_topic`

---

### UC-TOP-008

**Caso:** Criar com tags inválidas (mais de 20; chave vazia ou com mais de 64; valor com mais de 128; caractere fora do conjunto)  
**Então:** `400` `validation.failed`, com o campo em `details`.  
**Nível:** U, I  
**Testes:**
  - `src/core/validation/tests.rs::invalid_tags_fail_with_the_field_in_details`
  - `src/engine/topics/tests.rs::name_and_tags_are_validated_with_the_field_in_details`
  - `tests/topics.rs::invalid_names_and_tags_are_400_with_the_field_in_details`

---

### UC-TOP-009

**Caso:** Nome fora de `^[A-Za-z0-9_-]{1,100}$` (vazio, 101 caracteres, espaço, acento, `/`)  
**Então:** `400` `validation.invalid-name`.  
**Nível:** U, I  
**Testes:**
  - `src/core/validation/tests.rs::topic_name_accepts_the_documented_charset_and_length`
  - `src/core/validation/tests.rs::topic_name_rejects_empty_long_and_foreign_characters`
  - `src/engine/topics/tests.rs::name_and_tags_are_validated_with_the_field_in_details`
  - `tests/topics.rs::invalid_names_and_tags_are_400_with_the_field_in_details`

---

### UC-TOP-010

**Caso:** Nome terminado em `-dead-letter`  
**Então:** `400` `validation.reserved-name`.  
**Nível:** U, I  
**Testes:**
  - `src/core/validation/tests.rs::topic_name_ending_in_the_dead_letter_suffix_is_reserved`
  - `src/engine/topics/tests.rs::name_and_tags_are_validated_with_the_field_in_details`
  - `tests/topics.rs::invalid_names_and_tags_are_400_with_the_field_in_details`

---

### UC-TOP-011

**Caso:** O nome diferencia maiúsculas de minúsculas  
**Então:** `Pedidos` e `pedidos` coexistem como tópicos distintos.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::names_are_case_sensitive_duplicates_conflict_and_recreating_changes_the_id`

---

### UC-TOP-012

**Caso:** Criar com nome que já existe  
**Então:** `409` `topic.already-exists`.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::names_are_case_sensitive_duplicates_conflict_and_recreating_changes_the_id`

---

### UC-TOP-013

**Caso:** Campo que não vale para o tipo (`prefixes` numa fila, `fifo`, `volatile`, `ttl`, `maxDeliveries` ou `maxMessageBytes` num distribuidor)  
**Então:** `400` `validation.not-applicable`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/topics/tests.rs::fields_that_do_not_apply_to_the_type_are_refused`
  - `tests/topics.rs::fields_out_of_place_or_out_of_range_are_400`

---

### UC-TOP-014

**Caso:** `idleTimeout` fora de 60 a 604800, `ttl` fora de 60 a 31536000 ou `maxDeliveries` fora de 1 a 1000  
**Então:** `400` `validation.out-of-range`. Os limites exatos (59 e 60, 604800 e 604801 etc.) são aceitos e recusados como definido.  
**Nível:** U, I  
**Testes:**
  - `src/core/validation/tests.rs::ranges_are_inclusive_at_both_ends`
  - `src/engine/topics/tests.rs::idle_timeout_ttl_and_max_deliveries_have_exact_limits`
  - `tests/topics.rs::fields_out_of_place_or_out_of_range_are_400`

---

### UC-TOP-015

**Caso:** `maxMessageBytes` acima de `message.hard-limit`  
**Então:** `400` `validation.max-bytes-above-hard-limit`. Acima do geral (5 MB) e dentro do limite rígido: aceito.  
**Nível:** U, I  
**Testes:**
  - `src/engine/topics/tests.rs::max_message_bytes_may_exceed_the_default_but_not_the_hard_limit`
  - `tests/topics.rs::max_message_bytes_can_pass_the_default_but_not_the_hard_limit`

---

### UC-TOP-016

**Caso:** Distribuidor com mais de 20 prefixos, prefixo vazio, de mais de 100 caracteres ou com caractere fora de `A-Za-z0-9_-`  
**Então:** `400`.  
**Nível:** U, I  
**Testes:**
  - `src/core/validation/tests.rs::distributor_prefixes_follow_the_documented_limits`
  - `src/engine/topics/tests.rs::distributor_prefixes_are_validated`
  - `tests/topics.rs::distributor_prefixes_follow_the_limits`

---

### UC-TOP-017

**Caso:** Distribuidor com `prefixes` vazio é aceito  
**Então:** não copia a publicação para ninguém.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::a_distributor_shows_prefixes_and_none_of_the_queue_fields`

---

### UC-TOP-018

**Caso:** Corpo com campo desconhecido  
**Então:** `400` `validation.unknown-field`. Sem `name` ou sem `type`: `400` `validation.required`, com o campo em `details`.  
**Nível:** U, I  
**Testes:**
  - `tests/topics.rs::unknown_and_missing_fields_are_400_naming_the_field`

---

### UC-TOP-020

**Caso:** Recriar um tópico com o mesmo nome (depois de removê-lo) gera um `id` diferente.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::names_are_case_sensitive_duplicates_conflict_and_recreating_changes_the_id`

---

### UC-TOP-021

**Caso:** Listar sem tópicos  
**Então:** `200` com `items: []` e sem `nextCursor`.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::listing_without_topics_is_an_empty_page`

---

### UC-TOP-022

**Caso:** A listagem vem ordenada por nome por padrão e inclui as filas de dead-letter.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::every_queue_comes_with_a_read_only_dead_letter_in_the_listing`

---

### UC-TOP-023

**Caso:** `sort` por `name`, `id`, `createdAt` e cada um com `-` (decrescente); `sort` desconhecido  
**Então:** `400` `validation.failed`.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::listing_sorts_and_filters`

---

### UC-TOP-024

**Caso:** O filtro `name` devolve os tópicos cujo nome **contém** o texto, diferenciando maiúsculas de minúsculas.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::listing_sorts_and_filters`

---

### UC-TOP-026

**Caso:** `GET /topics/{topic}` devolve a definição; tópico inexistente  
**Então:** `404` `topic.not-found`.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::reading_a_topic_returns_it_and_an_unknown_one_is_404`

---

### UC-TOP-027

**Caso:** `GET` da dead-letter devolve `deadLetter: true`, `source` e os valores da fila de origem, somente leitura.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::every_queue_comes_with_a_read_only_dead_letter_in_the_listing`

---

### UC-TOP-028

**Caso:** `PATCH` parcial  
**Então:** só os campos enviados mudam. `tags`, quando enviado, **substitui o mapa inteiro**.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::patch_is_partial_tags_replace_and_null_goes_back_to_the_default`

---

### UC-TOP-029

**Caso:** `null` em `ttl`, `maxDeliveries` ou `maxMessageBytes` volta ao padrão do cluster (`effective` acompanha o padrão).  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::patch_is_partial_tags_replace_and_null_goes_back_to_the_default`

---

### UC-TOP-030

**Caso:** Novo `ttl` vale também para as mensagens já guardadas, a partir da próxima varredura.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_new_ttl_applies_to_messages_already_stored`
  - `tests/messages.rs::a_shorter_ttl_expires_what_is_already_stored_even_in_flight`

---

### UC-TOP-031

**Caso:** Novo `maxMessageBytes` só vale para as publicações seguintes; mensagens já aceitas não são rejeitadas.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::size_counts_bytes_against_the_topic_limit_or_the_general_one`
  - `tests/messages.rs::the_size_limit_counts_bytes_and_a_topic_may_exceed_the_general_one`

---

### UC-TOP-032

**Caso:** `PATCH` de `prefixes` num distribuidor vale a partir do commit e só para publicações posteriores.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::patching_distributor_prefixes_replaces_them`

---

### UC-TOP-034

**Caso:** `PATCH` com campo imutável (`name`, `id`, `type`, `volatile`, `fifo`), **mesmo com o valor atual**  
**Então:** `400` `validation.immutable-field`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/topics/tests.rs::patch_refuses_immutable_fields_even_with_the_current_value`
  - `tests/topics.rs::patch_refuses_immutable_misplaced_and_dead_letter_changes`

---

### UC-TOP-035

**Caso:** `PATCH` com campo que não vale para o tipo (`ttl` num distribuidor)  
**Então:** `400` `validation.not-applicable`. Fora da faixa ou acima do limite rígido: `400`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/topics/tests.rs::patch_validates_applicability_and_ranges`
  - `tests/topics.rs::patch_refuses_immutable_misplaced_and_dead_letter_changes`

---

### UC-TOP-036

**Caso:** `PATCH` na dead-letter  
**Então:** `409` `topic.read-only`.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::patch_refuses_immutable_misplaced_and_dead_letter_changes`

---

### UC-TOP-037

**Caso:** `PATCH` em tópico inexistente  
**Então:** `404` `topic.not-found`.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::reading_a_topic_returns_it_and_an_unknown_one_is_404`

---

### UC-TOP-038

**Caso:** Remover um tópico vazio  
**Então:** `204`; um `GET` posterior responde `404`.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::delete_removes_the_topic_and_its_dead_letter`

---

### UC-TOP-039

**Caso:** Remover uma fila com mensagens prontas, invisíveis (em processamento) e sem ack  
**Então:** `204`, sempre, sem checagem. Todas as mensagens somem (memória, disco e metadados).  
**Nível:** I, C  
**Testes:**
  - `src/engine/messages/tests.rs::deleting_a_queue_drops_its_messages_and_those_of_its_dead_letter`
  - `src/engine/messages/tests.rs::removing_a_topic_removes_its_folder_with_database_and_bodies`
  - `tests/messages.rs::deleting_a_queue_drops_its_ready_and_in_flight_messages`

---

### UC-TOP-040

**Caso:** Remover uma fila remove também a sua dead-letter, com as mensagens dela.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::delete_removes_the_topic_and_its_dead_letter`

---

### UC-TOP-041

**Caso:** `DELETE` na dead-letter  
**Então:** `409` `topic.read-only`.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::delete_removes_the_topic_and_its_dead_letter`

---

### UC-TOP-042

**Caso:** `DELETE` de tópico inexistente  
**Então:** `404` `topic.not-found` (inclusive na repetição depois de um `503` `cluster.commit-timeout`, que o cliente trata como sucesso).  
**Nível:** I, C  
**Testes:**
  - `tests/topics.rs::delete_removes_the_topic_and_its_dead_letter`

---

### UC-TOP-043

**Caso:** Remover um distribuidor  
**Então:** `204`; as filas que ele copiava não são afetadas.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::delete_removes_the_topic_and_its_dead_letter`

---

### UC-TOP-044

**Caso:** Prune em um nó: `Messages::prune` esvazia a fila (mensagens visíveis e invisíveis, próprias ou réplicas, em memória ou em disco)  
**Então:** Devolve quantas mensagens o nó **era dono**; o tópico fica; uma mensagem publicada depois é entregue normalmente.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests/prune.rs::pruning_removes_the_visible_and_the_invisible_messages_and_counts_them`

---

### UC-TOP-045

**Caso:** O mesmo `pruneId` chega de novo a um nó  
**Então:** Responde a primeira contagem e não remove nada novo (uma mensagem publicada depois do primeiro prune fica); um `pruneId` novo esvazia de novo.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests/prune.rs::a_repeated_prune_id_answers_the_same_and_removes_nothing_new`

---

### UC-TOP-046

**Caso:** Prune de um tópico que não existe, ou de um distribuidor  
**Então:** `404 topic.not-found`; `409 topic.wrong-type`.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests/prune.rs::pruning_an_unknown_topic_is_404_and_a_distributor_is_a_wrong_type`

---

### UC-TOP-047

**Caso:** `DELETE /topics/{topic}/messages` num cluster com mensagens visíveis e invisíveis, recebido por qualquer nó  
**Então:** `200` `{pruneId, removed, nodes}`: todos os nós foram esvaziados (nenhum entrega nada), `removed` conta cada mensagem uma vez e não uma por cópia, o nó que recebe esvazia a si mesmo sem rede, e a fila continua publicando e entregando.  
**Nível:** C  
**Testes:**
  - `tests/nodes_api.rs::pruning_empties_the_queue_on_every_node_and_the_queue_keeps_working`

---

### UC-TOP-048

**Caso:** Prune com um token sem `manage`, ou de um tópico que não existe  
**Então:** `403 auth.forbidden` (com `required: "manage"`); `404 topic.not-found`; com `manage` sobre o tópico, `200`.  
**Nível:** I  
**Testes:**
  - `tests/nodes_api.rs::pruning_an_unknown_topic_is_404_and_needs_the_manage_permission`

---

### UC-TOP-049

**Caso:** Um prune enquanto um nó não responde  
**Então:** `503 cluster.prune-incomplete` nomeando esse nó (na mensagem e em `details`); os outros nós foram esvaziados; repetir a chamada depois que o nó volta o esvazia e responde `200`.  
**Nível:** C  
**Testes:**
  - `tests/nodes_api.rs::a_prune_that_fails_on_a_node_names_it_and_repeating_it_is_safe`

---

### UC-TOP-050

**Caso:** `PUT /topics/{topic}` de um tópico que não existe e, depois, o mesmo `PUT` de novo  
**Então:** `201` com `Location` e o tópico; o segundo responde `200` com o mesmo tópico (mesmo `id`, `createdAt` e versão: nada mudou, nada é replicado). O corpo é validado como no `POST` (o nome vem do caminho; o nome da dead-letter é `400 validation.reserved-name`).  
**Nível:** U, I  
**Testes:**
  - `src/engine/topics/tests.rs::put_creates_and_an_equal_put_changes_nothing_and_keeps_the_id`
  - `src/engine/topics/tests.rs::put_validates_like_create_and_refuses_the_dead_letter_name`
  - `tests/topics.rs::put_creates_with_201_changes_with_200_and_an_equal_put_keeps_the_version`

---

### UC-TOP-051

**Caso:** `PUT` de um tópico existente com outros campos mutáveis, deixando alguns de fora  
**Então:** `200`: o tópico fica como declarado, o que ficou de fora volta ao padrão (`ttl`, `maxDeliveries`, `maxMessageBytes` para `null`, `tags` para `{}`), `id` e `createdAt` ficam (D215). Os prefixos de um distribuidor são substituídos.  
**Nível:** U, I  
**Testes:**
  - `src/engine/topics/tests.rs::put_replaces_the_mutable_fields_and_what_is_absent_goes_back_to_the_default`
  - `tests/topics.rs::put_creates_with_201_changes_with_200_and_an_equal_put_keeps_the_version`

---

### UC-TOP-052

**Caso:** `PUT` com outro `type`, `fifo` ou `volatile`, sem `recreate`; `name` no corpo; sem `type`; `recreate` com outro valor  
**Então:** `409 topic.immutable-mismatch` com cada campo diferente em `details` (só `type` quando o tipo difere) e nada muda; `400 validation.unknown-field`; `400`; `400 validation.failed` em `query.recreate`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/topics/tests.rs::put_with_another_type_fifo_or_volatile_is_refused_naming_each_field`
  - `tests/topics.rs::put_refuses_another_type_fifo_or_volatile_and_bad_bodies`

---

### UC-TOP-053

**Caso:** `PUT ?recreate=always` com outro `type`, `fifo` ou `volatile`  
**Então:** `201` com `Taba-Topic-Recreated: true` e `Location`: o tópico foi removido (com as mensagens e a dead-letter) e criado de novo com `id` novo, em todos os nós. Sem diferença nos imutáveis, `recreate` não muda nada. O dono recusa com `409 cluster.conflict` (`Retry-After: 1`) quando o tópico mudou entre a contagem e a decisão.  
**Nível:** U, I, C  
**Testes:**
  - `src/engine/topics/tests.rs::put_with_recreate_always_gives_a_new_id_with_the_new_shape`
  - `src/engine/topics/tests.rs::the_owner_refuses_a_recreation_of_a_topic_that_changed_in_the_meantime`
  - `src/engine/topics/tests.rs::needs_recreate_names_the_current_id_only_when_an_immutable_field_differs`
  - `tests/topics.rs::put_with_recreate_always_drops_the_messages_and_gives_a_new_id`
  - `tests/definitions.rs::a_recreation_reaches_every_node_and_drops_the_messages_everywhere`

---

### UC-TOP-054

**Caso:** `PUT ?recreate=if-empty` com outro campo imutável, numa fila com mensagens (visíveis ou em voo) ou vazia  
**Então:** Com mensagens: `409 topic.not-empty` (`details` em `messages`) e nada muda; vazia: recriada como no `always`. O nó que recebe a chamada conta em todos os nós e o dono só recria o `id` que foi contado.  
**Nível:** U, I, C  
**Testes:**
  - `src/engine/topics/tests.rs::the_owner_refuses_a_recreation_of_a_topic_that_changed_in_the_meantime`
  - `src/engine/topics/tests.rs::needs_recreate_names_the_current_id_only_when_an_immutable_field_differs`
  - `tests/topics.rs::put_with_recreate_if_empty_refuses_while_there_are_messages`
  - `tests/definitions.rs::if_empty_counts_the_messages_of_every_node_and_a_silent_node_is_503`

---

### UC-TOP-055

**Caso:** `DELETE /topics/{topic}?ifEmpty=true` numa fila com mensagens, numa vazia e num distribuidor  
**Então:** Com mensagens: `409 topic.not-empty`, a fila fica; vazia ou distribuidor: `204`; `ifEmpty=false` é o `DELETE` comum; outro valor é `400 validation.failed`.  
**Nível:** I, C  
**Testes:**
  - `tests/topics.rs::delete_if_empty_refuses_a_queue_with_messages`
  - `tests/definitions.rs::if_empty_counts_the_messages_of_every_node_and_a_silent_node_is_503`

---

### UC-TOP-056

**Caso:** `PUT` com um token de `create`, com um de `manage` e fora dos prefixos do token  
**Então:** Só `create`: `403 auth.forbidden` com `required: "manage"`; `manage` (que inclui `create`): `201` e `200`; outro prefixo: `403 auth.out-of-scope`.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::put_needs_manage_on_the_topic_and_create_alone_is_refused`

---

### UC-TOP-057

**Caso:** Dois `PUT` ao mesmo tempo em nós diferentes: criando o mesmo nome, ou alterando um tópico com corpos diferentes  
**Então:** O dono decide um de cada vez: um tópico é criado (um `201`, um `200`, mesmo `id`); com corpos diferentes, todos os nós terminam num dos dois corpos, nunca numa mistura.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::two_puts_creating_the_same_name_at_once_create_one_topic`
  - `tests/definitions.rs::two_puts_changing_a_topic_at_once_leave_the_same_state_on_every_node`

---

### UC-TOP-058

**Caso:** `PUT` num cluster: recebido por um nó que não é o dono, com um nó que não responde ou com o dono inalcançável  
**Então:** A recriação chega a todos os nós e nenhum nó entrega as mensagens antigas; `if-empty` conta as mensagens guardadas em qualquer nó; um nó que não responde à contagem dá `503`, e o `DELETE` com `ifEmpty` também, sem mudar nada; o dono inalcançável dá `503 cluster.quorum-unavailable` e nada é aplicado.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::a_recreation_reaches_every_node_and_drops_the_messages_everywhere`
  - `tests/definitions.rs::if_empty_counts_the_messages_of_every_node_and_a_silent_node_is_503`
  - `tests/definitions.rs::a_put_whose_owner_is_unreachable_fails_with_503`

---

### UC-TOP-059

**Caso:** Um tópico com o nome de um dispositivo reservado do Windows (`con`, `nul`, `com1`...)  
**Então:** no Windows a pasta ganha a marca `~_` e o tópico grava e lê como qualquer outro; nos outros sistemas a pasta não muda (D80)  
**Nível:** U  
**Testes:**
  - `src/storage/messages/tests.rs::a_topic_named_like_a_reserved_windows_device_has_a_folder`

---


## MSG: Publicação e o corpo da mensagem

### UC-MSG-001

**Caso:** Publicar JSON válido, sem `Content-Type`  
**Então:** `201`, `PublishResponse` com `id` GUID v7, e a mensagem fica com `contentType: application/json`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::publishing_returns_increasing_guid_v7_ids`
  - `tests/messages.rs::publishing_json_without_content_type_and_consuming_it_back`
  - `tests/messages.rs::the_json_body_comes_back_exactly_as_it_was_sent`

---

### UC-MSG-002

**Caso:** Publicar texto (`text/plain; charset=utf-8`)  
**Então:** `201`, e o `contentType` guarda o parâmetro `charset`.  
**Nível:** I  
**Testes:**
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-MSG-003

**Caso:** Publicar binário (`image/png`)  
**Então:** `201`, e os bytes ficam guardados exatamente como vieram, sem reserializar nem codificar.  
**Nível:** I  
**Testes:**
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-MSG-004

**Caso:** `Content-Type` que não é um media type válido, ou com mais de 255 caracteres  
**Então:** `400` `validation.invalid-content-type`.  
**Nível:** U, I  
**Testes:**
  - `src/core/content/tests.rs::rejects_what_is_not_a_media_type`
  - `src/engine/messages/tests.rs::publishing_validates_content_type_and_body`
  - `tests/messages.rs::invalid_content_type_and_invalid_bodies_are_400`

---

### UC-MSG-005

**Caso:** Corpo `application/json` (ou `*/*+json`) que não é JSON válido  
**Então:** `400` `validation.invalid-body`.  
**Nível:** U, I  
**Testes:**
  - `src/core/content/tests.rs::only_json_and_utf8_text_are_validated`
  - `src/engine/messages/tests.rs::publishing_validates_content_type_and_body`
  - `tests/messages.rs::invalid_content_type_and_invalid_bodies_are_400`

---

### UC-MSG-006

**Caso:** Corpo `text/*` que não é UTF-8 válido  
**Então:** `400` `validation.invalid-body`.  
**Nível:** U, I  
**Testes:**
  - `src/core/content/tests.rs::only_json_and_utf8_text_are_validated`
  - `src/engine/messages/tests.rs::publishing_validates_content_type_and_body`
  - `tests/messages.rs::invalid_content_type_and_invalid_bodies_are_400`

---

### UC-MSG-007

**Caso:** Corpo de qualquer outro tipo não é validado (bytes arbitrários são aceitos).  
**Nível:** I  
**Testes:**
  - `src/core/content/tests.rs::only_json_and_utf8_text_are_validated`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-MSG-008

**Caso:** O tamanho conta os **bytes enviados** (não o base64). Corpo com exatamente `maxMessageBytes` é aceito; um byte a mais  
**Então:** `413` `message.too-large`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/tests.rs::size_counts_bytes_against_the_topic_limit_or_the_general_one`
  - `tests/messages.rs::the_size_limit_counts_bytes_and_a_topic_may_exceed_the_general_one`

---

### UC-MSG-009

**Caso:** Sem `maxMessageBytes` no tópico vale `message.max-bytes` (5 MB); um tópico com `maxMessageBytes` maior que o geral aceita mensagens maiores, até o limite rígido.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::size_counts_bytes_against_the_topic_limit_or_the_general_one`
  - `tests/messages.rs::the_size_limit_counts_bytes_and_a_topic_may_exceed_the_general_one`

---

### UC-MSG-010

**Caso:** Publicar em tópico inexistente  
**Então:** `404` `topic.not-found`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::unknown_topics_are_404`
  - `tests/messages.rs::unknown_topics_are_404_and_a_distributor_is_not_consumed`

---

### UC-MSG-011

**Caso:** `groupId` válido (1 a 128 caracteres de `A-Za-z0-9_-.:`) numa fila comum  
**Então:** aceito e devolvido no `GET`. Inválido (vazio, mais de 128, caractere fora do conjunto): `400`.  
**Nível:** U, I  
**Testes:**
  - `src/core/validation/tests.rs::message_keys_accept_1_to_128_chars_of_the_tag_set`
  - `src/engine/messages/tests.rs::group_id_is_validated_and_deduplication_is_fifo_only`
  - `tests/messages.rs::group_and_deduplication_ids_are_validated`

---

### UC-MSG-012

**Caso:** `deduplicationId` numa fila que não é FIFO  
**Então:** `400` `validation.not-applicable`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::group_id_is_validated_and_deduplication_is_fifo_only`
  - `tests/messages.rs::group_and_deduplication_ids_are_validated`

---

### UC-MSG-013

**Caso:** O `id` é gerado pelo nó coordenador antes do registro, é um GUID v7 em minúsculas e ordenável por tempo  
**Então:** duas publicações sequenciais têm `id` crescente.  
**Nível:** U, I  
**Testes:**
  - `src/core/id/tests.rs::generator_is_strictly_increasing_even_within_the_same_millisecond`
  - `src/engine/messages/tests.rs::publishing_returns_increasing_guid_v7_ids`

---

### UC-MSG-014

**Caso:** A resposta só sai depois de o commit estar confirmado no quórum (a mensagem já é entregável no instante em que o cliente recebe o `id`).  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-MSG-015

**Caso:** Publicar por qualquer nó do cluster funciona  
**Então:** o nó que recebe é o coordenador, e a mensagem acaba nos nós responsáveis pelo bloco.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-MSG-016

**Caso:** Sem quórum  
**Então:** `503` `cluster.quorum-unavailable` com `Retry-After`, e a mensagem **não** foi aceita (nenhum `GET` a vê).  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-MSG-018

**Caso:** `PublishResponse` numa fila comum não traz `duplicate`; o campo só existe na fila FIFO.  
**Nível:** I  
**Testes:**
  - `tests/messages.rs::publishing_json_without_content_type_and_consuming_it_back`

---

### UC-MSG-019

**Caso:** Publicar com `X-Request-Id`  
**Então:** a resposta devolve o mesmo valor.  
**Nível:** I  
**Testes:**
  - `tests/messages.rs::publishing_json_without_content_type_and_consuming_it_back`

---

### UC-MSG-020

**Caso:** A mensagem publicada preserva o `groupId` e o `contentType` por todo o ciclo (publicação, entrega, reentrega e dead-letter).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::each_message_keeps_its_content_type_and_group_in_a_mixed_batch`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---


### UC-MSG-021

**Caso:** Publicar muitas mensagens numa requisição (`POST /topics/{topic}/messages/batch`), uma delas inválida  
**Então:** `200` com um resultado por item na ordem: `201` e o `id` de cada mensagem publicada, o erro (`400 validation.invalid-body`, `validation.invalid-content-type`) só nos itens ruins, que não criam nada; as mensagens são consumidas como se publicadas uma a uma  
**Nível:** I  
**Testes:**
  - `tests/messages_batch.rs::a_batch_publishes_one_message_per_item_and_a_bad_item_fails_alone`

---


### UC-MSG-022

**Caso:** O corpo de um item do lote vem na forma em que o `GET` o entrega: JSON, uma string para `text/*`, base64 com `bodyEncoding`  
**Então:** o JSON é guardado byte a byte; o texto e o base64 viram os bytes deles; um tipo binário sem base64, uma string que não é base64 ou outro `bodyEncoding` é `400 validation.invalid-body` naquele item  
**Nível:** U e I  
**Testes:**
  - `src/core/content/tests.rs::a_body_of_a_batch_comes_in_the_form_the_get_delivers`
  - `tests/messages_batch.rs::a_batch_publishes_one_message_per_item_and_a_bad_item_fails_alone`

---


### UC-MSG-023

**Caso:** Um lote sem itens, com mais que `api.batch.max-messages`, acima de `api.batch.max-bytes`, com campo desconhecido ou faltando, que não é JSON ou para um tópico que não existe; um item acima de `maxMessageBytes`  
**Então:** a requisição inteira é recusada antes de qualquer item (`400 validation.out-of-range`, `413 message.too-large`, `400 validation.unknown-field`, `400 validation.required`, `415 media.unsupported`, `404 topic.not-found`); só o item grande é `413 message.too-large` e os outros são publicados  
**Nível:** I  
**Testes:**
  - `tests/messages_batch.rs::a_batch_outside_the_limits_is_refused_whole_and_a_large_item_fails_alone`

---

### UC-MSG-024

**Caso:** Um nó que é o único nó responsável pelas suas mensagens (`replication.factor=1`, `write.quorum=1`) publica, entrega, confirma e troca a invisibilidade, em lote e em chamadas avulsas; um recibo velho entre os acks de um lote; outra operação já pendente sobre uma mensagem  
**Então:** cada operação é aplicada direto no motor, sem registro nem commit para si mesmo (`taba.write.received` fica em zero, `taba.write.coordinated` conta todas), e as respostas são as mesmas das duas fases: o lote é entregue inteiro, uma vez e em ordem, só o recibo velho é `409 message.stale-receipt`, a visibilidade `0` entrega a mensagem de novo com `deliveryCount` 2; a mensagem tomada pelo nó sozinho recusa outro registro (`409 cluster.conflict`) até ser solta, e uma operação pendente recusa a tomada ([D191](30-decisoes.md))  
**Nível:** U, C  
**Testes:**
  - `tests/single_node.rs::alone_the_batches_publish_deliver_and_ack_without_the_two_phases`
  - `tests/single_node.rs::alone_the_single_calls_and_the_visibility_take_the_same_path`
  - `src/cluster/replication/replica/tests.rs::the_hold_of_the_node_alone_excludes_a_pending_operation_on_the_same_message`

---

### UC-MSG-025

**Caso:** Uma mensagem é publicada com `delaySeconds` (fila comum, um nó): outras mensagens, uma com `delaySeconds` 0, uma mensagem atrasada confirmada antes da primeira entrega e um atraso maior que o `ttl` da fila  
**Então:** a mensagem atrasada não é entregue até o atraso passar, e as outras são; no prazo ela é entregue com `deliveryCount` 1 (o atraso não é uma entrega); `0` ou sem o campo está pronta na hora; um ack com recibo inventado antes da primeira entrega é `409 message.stale-receipt` e não muda nada; uma mensagem atrasada além do `ttl` expira sem ser entregue ([D200](30-decisoes.md))  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests.rs::a_delayed_message_is_invisible_until_the_delay_passes_and_then_is_a_first_delivery`
  - `src/engine/messages/tests.rs::a_delay_of_zero_or_none_is_ready_at_once_and_a_delayed_message_cannot_be_acked_before_delivery`
  - `src/engine/messages/tests.rs::a_message_delayed_longer_than_the_ttl_expires_without_being_delivered`

---

### UC-MSG-026

**Caso:** `delaySeconds` numa fila FIFO, acima de `delivery.visibility-timeout.max`, negativo ou que não é número, num distribuidor com uma fila comum e uma FIFO, e num item de um lote  
**Então:** uma fila FIFO o recusa (`400 validation.not-applicable`), também por outro nó; um valor acima do teto é `400 validation.out-of-range` e o próprio teto é aceito; um valor negativo é `400 validation.out-of-range` e texto é `400 validation.failed`; num distribuidor toda cópia é atrasada e a cópia para a fila FIFO falha sozinha; um item do lote com atraso é publicado e atrasado, os outros não, e um item do tipo errado recusa a requisição  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests.rs::delay_seconds_is_refused_on_a_fifo_queue_and_above_the_visibility_ceiling`
  - `src/engine/messages/tests.rs::a_delayed_publication_to_a_distributor_delays_every_copy_and_a_fifo_copy_fails_alone`
  - `tests/replication.rs::delay_seconds_is_checked_on_the_api_before_anything_is_stored`

---

### UC-MSG-027

**Caso:** Uma mensagem é publicada com `delaySeconds=60` por um nó de um cluster de três nós, e consumida por cada nó antes e depois do atraso  
**Então:** todo nó responsável guarda o mesmo `invisibleUntil` (a publicação mais 60 s) com `deliveryCount` 0; nenhum nó a entrega antes do prazo, nem com long polling; depois do prazo ela é entregue com `deliveryCount` 1 ([D200](30-decisoes.md))  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_delayed_message_is_invisible_on_every_copy_until_the_delay_passes`

---

### UC-MSG-028

**Caso:** Um nó que é o único nó responsável pelas suas mensagens (`replication.factor=1`) recebe uma publicação com atraso numa chamada avulsa e outra num lote, junto de um item do lote sem atraso  
**Então:** o motor as aplica direto (sem as duas fases) e guarda o prazo: só o item sem atraso é entregue; 29 s depois ainda nada; aos 30 s as duas mensagens atrasadas são entregues ([D200](30-decisoes.md), [D191](30-decisoes.md))  
**Nível:** C  
**Testes:**
  - `tests/single_node.rs::alone_a_delayed_publication_in_a_batch_and_in_a_single_call_waits_for_the_deadline`

---

### UC-MSG-029

**Caso:** Um consumidor manda mensagens entregues para a dead-letter da fila agora (`POST /topics/{topic}/messages/dead-letter`, o `reject` sem requeue do AMQP), cada uma com o seu `receiptToken`  
**Então:** cada uma é movida de forma atômica, pelo mesmo caminho do `maxDeliveries`, com `deadLetterReason` `rejected` (ou `max-deliveries` quando pedido); um recibo vencido falha sozinho; um `reason` desconhecido é `400`; no cluster qualquer nó aceita a chamada e encaminha cada item ao dono da mensagem ([12](12-entrega.md#dead-letter-a-pedido))  
**Nível:** I, C  
**Testes:**
  - `tests/routing.rs::a_delivered_message_goes_to_the_dead_letter_on_request_with_its_reason`
  - `tests/routing.rs::the_dead_letter_route_reaches_the_owner_from_any_node`

---




## CNS: Consumo (`GET`), long polling e `autoCreate`

### UC-CNS-001

**Caso:** `GET` numa fila com mensagens  
**Então:** `200`, `messages` com `id`, `body`, `contentType`, `receiptToken`, `deliveryCount: 1`, `publishedAt` e `invisibleUntil`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::consuming_delivers_the_message_with_its_metadata`
  - `tests/messages.rs::publishing_json_without_content_type_and_consuming_it_back`

---

### UC-CNS-002

**Caso:** `GET` sem mensagens prontas  
**Então:** `200` com `messages: []`, **nunca** `204`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::consuming_delivers_the_message_with_its_metadata`
  - `tests/messages.rs::a_delivered_message_is_invisible_and_returns_with_a_new_receipt_after_the_timeout`

---

### UC-CNS-003

**Caso:** `maxMessages` sem informar vale 10 (`delivery.max-messages.default`); informado, devolve até esse número; fora de 1 a `delivery.max-messages.max`  
**Então:** `400` `validation.out-of-range`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::max_messages_defaults_to_10_and_must_be_in_range`
  - `tests/messages.rs::consume_parameters_are_checked`

---

### UC-CNS-004

**Caso:** O `GET` devolve o que estiver pronto, sem esperar completar `maxMessages` (com `waitTime` 0).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::max_messages_defaults_to_10_and_must_be_in_range`
  - `src/engine/messages/tests.rs::consuming_returns_what_is_ready_without_waiting_to_fill_the_batch`
  - `tests/messages.rs::a_delivered_message_is_invisible_and_returns_with_a_new_receipt_after_the_timeout`

---

### UC-CNS-005

**Caso:** `visibilityTimeout` sem informar vale 120 s; informado vale o informado; fora de 0 a `delivery.visibility-timeout.max`  
**Então:** `400`. O `invisibleUntil` devolvido é `agora + visibilityTimeout`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_delivered_message_is_invisible_until_the_timeout_and_then_comes_back`
  - `src/engine/messages/tests.rs::visibility_timeout_zero_makes_the_message_deliverable_again_at_once`
  - `tests/messages.rs::consume_parameters_are_checked`

---

### UC-CNS-006

**Caso:** Uma mensagem entregue fica invisível  
**Então:** um segundo `GET` dentro do prazo não a devolve.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_delivered_message_is_invisible_until_the_timeout_and_then_comes_back`
  - `tests/messages.rs::a_delivered_message_is_invisible_and_returns_with_a_new_receipt_after_the_timeout`

---

### UC-CNS-007

**Caso:** Sem ack até o fim do prazo, a mensagem volta a ser entregue, com `deliveryCount` incrementado e um `receiptToken` **novo** (o anterior não é mais aceito).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_delivered_message_is_invisible_until_the_timeout_and_then_comes_back`
  - `tests/messages.rs::a_delivered_message_is_invisible_and_returns_with_a_new_receipt_after_the_timeout`

---

### UC-CNS-008

**Caso:** Corpo JSON sai como **JSON nativo** (objeto, lista, texto, número, booleano, `null`), exatamente como foi enviado, sem `bodyEncoding`.  
**Nível:** I  
**Testes:**
  - `src/core/content/tests.rs::renders_json_text_and_base64`
  - `src/engine/messages/tests.rs::each_message_keeps_its_content_type_and_group_in_a_mixed_batch`
  - `tests/messages.rs::publishing_json_without_content_type_and_consuming_it_back`
  - `tests/messages.rs::the_json_body_comes_back_exactly_as_it_was_sent`

---

### UC-CNS-009

**Caso:** Corpo `text/*` em UTF-8 (ou sem `charset`) sai como **string**, sem `bodyEncoding`.  
**Nível:** I  
**Testes:**
  - `src/core/content/tests.rs::renders_json_text_and_base64`
  - `src/engine/messages/tests.rs::each_message_keeps_its_content_type_and_group_in_a_mixed_batch`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-CNS-010

**Caso:** Corpo de qualquer outro tipo, e `text/*` com outro `charset`, sai em **base64**, com `bodyEncoding: "base64"`.  
**Nível:** I  
**Testes:**
  - `src/core/content/tests.rs::renders_json_text_and_base64`
  - `src/engine/messages/tests.rs::each_message_keeps_its_content_type_and_group_in_a_mixed_batch`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-CNS-011

**Caso:** `*/*+json` (por exemplo, `application/vnd.api+json`) é tratado como JSON.  
**Nível:** U, I  
**Testes:**
  - `src/core/content/tests.rs::json_kinds_include_plus_json_suffixes`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-CNS-012

**Caso:** Num lote com JSON, texto e binário, cada mensagem sai na forma do seu `contentType`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::each_message_keeps_its_content_type_and_group_in_a_mixed_batch`
  - `tests/messages.rs::a_mixed_batch_keeps_each_content_type_and_the_exact_bytes`

---

### UC-CNS-013

**Caso:** Não há garantia de ordem entre mensagens de uma fila comum; o teste não pode exigir ordem de entrega. As duas pontas do GUID v7 são consumidas de forma intercalada (efeito sanfona).  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::inside_a_band_the_oldest_and_the_newest_alternate_like_an_accordion`

---

### UC-CNS-014

**Caso:** A mensagem só chega ao cliente depois de a invisibilidade estar commitada no quórum.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own`

---

### UC-CNS-015

**Caso:** Mensagem vencida por `ttl` (mesmo antes da varredura) não é entregue.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_message_past_its_ttl_is_not_delivered`
  - `tests/messages.rs::a_message_past_its_ttl_is_not_delivered`

---

### UC-CNS-016

**Caso:** Consumir da dead-letter  
**Então:** `GET` normal, com `deadLetteredAt` e `deadLetterReason` nas mensagens.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::the_dead_letter_is_a_common_queue_for_publish_and_consume`
  - `tests/messages.rs::the_dead_letter_can_be_published_to_and_consumed`

---

### UC-CNS-017

**Caso:** `GET` num distribuidor  
**Então:** `409` `topic.wrong-type`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_distributor_cannot_be_consumed`
  - `tests/messages.rs::unknown_topics_are_404_and_a_distributor_is_not_consumed`

---

### UC-CNS-018

**Caso:** `GET` num tópico que não existe, sem `autoCreate`  
**Então:** `404` `topic.not-found`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::unknown_topics_are_404`
  - `src/engine/messages/tests.rs::deleting_the_topic_ends_a_long_poll_with_not_found`
  - `tests/messages.rs::unknown_topics_are_404_and_a_distributor_is_not_consumed`

---

### UC-CNS-019

**Caso:** O registro de invisibilidade de uma mensagem falha e há outras prontas (fila FIFO; na fila comum o dono entrega sozinho, D199)  
**Então:** o rollback segue em outra thread, o `GET` passa ao próximo ID sem esperar, e a mensagem que falhou **nunca** entra na resposta.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::a_get_whose_registrations_fail_answers_503_and_leaves_the_messages_ready`

---

### UC-CNS-020

**Caso:** Ao menos uma mensagem capturada e outras falharam  
**Então:** `200` com as que conseguiu (menos que `maxMessages`).  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::a_get_tries_the_next_ids_after_a_failed_registration_up_to_the_attempt_limit`

---

### UC-CNS-021

**Caso:** **Nenhuma** mensagem capturada e houve falha no registro  
**Então:** `200` sem mensagens, sem erro: o cliente repete e recebe as mensagens quando o canal volta; um `GET` com `waitTime` vira ouvinte e não é afetado ([12](12-entrega.md#o-que-acontece-por-dentro), D247.1)  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::a_get_whose_registrations_fail_answers_503_and_leaves_the_messages_ready`

---

### UC-CNS-022

**Caso:** O número de falhas toleradas por `GET` é limitado por `delivery.get.max-attempts`; esgotado, aplica-se UC-CNS-020 ou UC-CNS-021. Só na fila FIFO: na fila comum o dono entrega sozinho (D199, UC-ENT-032) e nenhum registro pode falhar.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::a_get_tries_the_next_ids_after_a_failed_registration_up_to_the_attempt_limit`

---

### UC-CNS-023

**Caso:** Se o rollback não chega a uma réplica, o pendente expira por `write.pending.ttl` e a mensagem segue pronta como estava.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_rollback_that_does_not_arrive_leaves_a_pending_that_expires_by_itself`
  - `src/cluster/replication/replica/tests.rs::only_the_pendings_past_the_ttl_expire_and_the_newer_ones_stay`

---

### UC-CNS-024

**Caso:** `waitTime` de 0 a 20 é aceito (padrão 0, responde na hora); fora da faixa  
**Então:** `400` `validation.out-of-range`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/tests.rs::wait_time_is_limited_to_0_20`
  - `tests/messages.rs::consume_parameters_are_checked`

---

### UC-CNS-025

**Caso:** Com `waitTime > 0` e fila vazia, o `GET` espera; uma mensagem publicada durante a espera é devolvida **sem** esperar o fim do tempo.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::long_polling_returns_as_soon_as_a_message_arrives`
  - `src/engine/messages/tests.rs::long_polling_notices_a_message_whose_invisibility_ends`
  - `tests/messages.rs::long_polling_returns_as_soon_as_a_message_is_published`

---

### UC-CNS-026

**Caso:** Com `waitTime > 0` e nenhuma mensagem chegando, responde `200` com `messages: []` ao fim do tempo.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::long_polling_ends_with_an_empty_list`
  - `tests/messages.rs::long_polling_ends_with_an_empty_list_when_nothing_arrives`

---

### UC-CNS-027

**Caso:** Com long polling, o `GET` devolve a primeira mensagem que chegar, sem esperar completar `maxMessages`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::long_polling_returns_as_soon_as_a_message_arrives`
  - `tests/messages.rs::long_polling_returns_as_soon_as_a_message_is_published`

---

### UC-CNS-028

**Caso:** O cliente desconecta durante a espera  
**Então:** o ouvinte é removido (nenhuma mensagem é entregue a uma conexão morta, e o recurso é liberado).  
**Nível:** I  
**Testes:**
  - `tests/messages.rs::a_client_that_gives_up_does_not_swallow_the_next_message`

---

### UC-CNS-029

**Caso:** Vários `GET` em espera no mesmo tópico  
**Então:** cada mensagem nova vai ao primeiro da fila de ouvintes, na ordem de chegada.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::waiting_gets_are_served_in_the_order_they_arrived`
  - `src/engine/messages/tests.rs::one_publish_with_several_messages_wakes_the_next_waiting_get_too`

---

### UC-CNS-030

**Caso:** Long polling em espera num nó e mensagem publicada em outro nó do cluster  
**Então:** o consumidor recebe a mensagem (aviso entre nós + `take`).  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_long_poll_on_one_node_is_woken_by_a_message_that_arrives_at_another`

---

### UC-CNS-031

**Caso:** `autoCreate=true` num nome que não existe cria uma fila **volátil** por padrão (`volatile` padrão `true`), com `idleTimeout` 600 s, e já conta como consumidor.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::auto_create_makes_a_volatile_queue_with_the_default_idle_timeout`
  - `src/engine/messages/tests.rs::without_auto_create_a_missing_topic_is_404_and_a_bad_flag_is_400`
  - `tests/volatile.rs::auto_create_on_get_makes_a_volatile_queue_and_the_get_counts`

---

### UC-CNS-032

**Caso:** `autoCreate` com `volatile=false`, `idleTimeout`, `fifo=true` e `tag.<chave>=<valor>` cria a fila com esses atributos.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::auto_create_takes_the_creation_attributes_from_the_query`
  - `tests/volatile.rs::auto_create_takes_idle_timeout_fifo_volatile_and_tags_from_the_query`

---

### UC-CNS-033

**Caso:** `autoCreate` num tópico que já existe e é fila  
**Então:** os parâmetros de criação são **ignorados** e o `GET` é um consumo normal.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::auto_create_on_an_existing_queue_ignores_the_creation_parameters`
  - `tests/volatile.rs::auto_create_is_idempotent_never_makes_a_distributor_and_refuses_bad_names`

---

### UC-CNS-034

**Caso:** `autoCreate` num nome que pertence a um distribuidor  
**Então:** `409` `topic.wrong-type`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::auto_create_never_makes_a_distributor_and_refuses_bad_names`
  - `tests/volatile.rs::auto_create_is_idempotent_never_makes_a_distributor_and_refuses_bad_names`

---

### UC-CNS-035

**Caso:** `autoCreate` com nome terminado em `-dead-letter`  
**Então:** `400` `validation.reserved-name`. Nome inválido: `400` `validation.invalid-name`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::auto_create_never_makes_a_distributor_and_refuses_bad_names`
  - `tests/volatile.rs::auto_create_is_idempotent_never_makes_a_distributor_and_refuses_bad_names`

---

### UC-CNS-036

**Caso:** `autoCreate` que esbarra em `topics.volatile.max-count`  
**Então:** `422` `topic.volatile-limit`. Sem o teto definido, não há limite.  
**Nível:** I, C  
**Testes:**
  - `src/engine/messages/tests.rs::auto_create_stops_at_the_volatile_ceiling_but_post_does_not`
  - `tests/volatile.rs::the_volatile_ceiling_refuses_auto_create_with_422`

---

### UC-CNS-037

**Caso:** `autoCreate` de fila FIFO com `replication.factor` 1 (o perfil de um nó)  
**Então:** a fila é criada e aceita mensagens: o quórum da FIFO é `min(2, fator)` (o `topic.fifo-needs-replication` não é mais devolvido).  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::auto_create_accepts_fifo_with_any_replication_factor`

---

### UC-CNS-038

**Caso:** Vários consumidores com `autoCreate` ao mesmo tempo no mesmo nome  
**Então:** um cria, os demais tratam como "já existe" e seguem como consumo normal, sem erro `409`.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests.rs::consumers_racing_to_auto_create_the_same_name_all_succeed`

---

### UC-CNS-040

**Caso:** `autoCreate` exige as permissões `consume` **e** `create` (com autenticação ligada).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::creating_by_auto_create_needs_the_create_permission_but_consuming_does_not`
  - `tests/volatile.rs::auto_create_needs_consume_and_create_but_a_plain_consume_only_needs_consume`
  - `tests/volatile.rs::auto_create_stays_inside_the_token_prefixes`

---


## ACK: Confirmação do consumo

### UC-ACK-001

**Caso:** Ack com o `receiptToken` da última entrega  
**Então:** `204`, e a mensagem some do tópico (nenhum `GET` a devolve, nem depois do prazo).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::ack_removes_the_message_and_a_second_ack_is_not_found`
  - `tests/messages.rs::ack_removes_the_message_for_good`

---

### UC-ACK-002

**Caso:** Ack sem `receiptToken` na query  
**Então:** `400` `validation.required`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::missing_fields_are_reported_together`
  - `tests/messages.rs::ack_validates_the_request_and_the_topic`

---

### UC-ACK-003

**Caso:** Um segundo ack da mesma mensagem  
**Então:** `404` `message.not-found`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::ack_removes_the_message_and_a_second_ack_is_not_found`
  - `tests/messages.rs::ack_removes_the_message_for_good`

---

### UC-ACK-004

**Caso:** Ack com token obsoleto (a mensagem foi reentregue a outro consumidor)  
**Então:** `409` `message.stale-receipt`, e **nada muda** (a mensagem continua do segundo consumidor).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::only_the_last_delivery_token_acks_and_it_stays_valid_until_redelivery`
  - `tests/messages.rs::a_stale_token_is_409_and_changes_nothing`

---

### UC-ACK-005

**Caso:** Ack depois de vencido o prazo mas **antes** da reentrega  
**Então:** o token continua válido e o ack vale.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::only_the_last_delivery_token_acks_and_it_stays_valid_until_redelivery`
  - `src/engine/messages/tests.rs::ack_after_the_deadline_but_before_redelivery_still_works`
  - `tests/messages.rs::a_stale_token_is_409_and_changes_nothing`
  - `tests/messages.rs::ack_after_the_deadline_but_before_redelivery_works`

---

### UC-ACK-006

**Caso:** Ack de mensagem vencida por `ttl`  
**Então:** `404` `message.not-found`, também no caminho do cluster e antes de o varredor apagar a mensagem: o registro do ack e da visibilidade confere o `ttl` pela regra do varredor (PRB-068).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_message_past_its_ttl_is_not_found_for_ack_and_visibility`
  - `tests/messages.rs::a_message_past_its_ttl_cannot_be_acked_or_extended`
  - `src/engine/messages/tests/cluster.rs::the_registration_of_an_ack_or_a_visibility_refuses_a_message_past_its_ttl_before_the_sweep`

---

### UC-ACK-007

**Caso:** Ack em distribuidor  
**Então:** `409` `topic.wrong-type`. Em tópico inexistente: `404` `topic.not-found`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::ack_checks_the_topic_first`
  - `tests/messages.rs::ack_validates_the_request_and_the_topic`

---

### UC-ACK-008

**Caso:** Sem quórum, o ack é cancelado (rollback)  
**Então:** `503` `cluster.quorum-unavailable` e a mensagem **continua disponível** (volta ao fim do prazo).  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::an_ack_that_cannot_reach_the_primary_fails_and_the_message_stays`
  - `tests/replication.rs::a_rollback_that_does_not_arrive_leaves_a_pending_that_expires_by_itself`

---

### UC-ACK-009

**Caso:** O ack é decidido por quórum **com o primário**  
**Então:** com o primário fora do quórum o ack não se efetiva.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::an_ack_that_cannot_reach_the_primary_fails_and_the_message_stays`

---

### UC-ACK-010

**Caso:** Falha numa réplica fora do quórum, já decidido o ack  
**Então:** não cancela; o coordenador insiste até `write.commit.timeout` e, esgotado, o bloco fica abaixo do fator pleno (evento, não falha de saúde).  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::an_ack_decided_by_the_quorum_is_not_undone_by_a_replica_that_is_down`

---

### UC-ACK-011

**Caso:** Na fila comum o ack remove a mensagem e os metadados sem deixar tombstone  
**Então:** a ausência do ID basta.  
**Nível:** I, C  
**Testes:**
  - `tests/messages.rs::ack_removes_the_message_for_good`

---

### UC-ACK-012

**Caso:** Ack depois de a fila volátil ter sido excluída  
**Então:** `404` `topic.not-found`.  
**Nível:** I  
**Testes:**
  - `tests/messages.rs::ack_and_visibility_after_the_topic_is_removed_are_404`

---

### UC-ACK-013

**Caso:** Ack de uma mensagem em disco (overflow) remove a linha do banco e o arquivo `.body`, nessa ordem.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_message_on_disk_is_delivered_again_and_acked_like_any_other`
  - `tests/messages.rs::the_dead_letter_receives_the_body_file_of_a_message_on_disk`

---


### UC-ACK-014

**Caso:** Confirmar muitas mensagens numa requisição (`POST /topics/{topic}/messages/ack`), com um recibo velho, um id desconhecido, um ack repetido e um item sem `receiptToken`  
**Então:** `200` com um resultado por item: `204` em cada confirmada, `409 message.stale-receipt`, `404 message.not-found` e `400 validation.required` só nesses itens; a mensagem do recibo velho fica e o recibo certo ainda a confirma; um tópico que não existe recusa a requisição inteira  
**Nível:** I  
**Testes:**
  - `tests/messages_batch.rs::a_batch_of_acks_removes_each_message_and_a_stale_or_unknown_item_fails_alone`

### UC-ACK-015

**Caso:** O commit de um ack chega a uma cópia e não ao dono, e o nó que o coordenava se perde; a mensagem recebe ack de novo, ou é consumida por uma transação, só com esses dois nós de pé  
**Então:** a cópia que já consumiu a mensagem concorda, o quórum fecha e a mensagem sai do dono ([12-entrega.md](12-entrega.md))  
**Nível:** C  
**Testes:**
  - `tests/transactions_cluster.rs::an_ack_that_reached_one_copy_before_its_coordinator_was_lost_does_not_hold_the_message_forever`

---


## VIS: Alteração da invisibilidade

### UC-VIS-001

**Caso:** `PUT` com `receiptToken` válido e `visibilityTimeout` de 0 a `delivery.visibility-timeout.max`  
**Então:** `200` `VisibilityResponse` com `id` e o novo `invisibleUntil`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::visibility_replaces_the_deadline_without_touching_count_or_token`
  - `src/engine/messages/tests.rs::visibility_works_on_a_message_on_disk`
  - `tests/messages.rs::visibility_replaces_the_deadline_and_keeps_count_and_token`

---

### UC-VIS-002

**Caso:** O novo prazo é `agora + visibilityTimeout`, **não** um acréscimo ao prazo atual (encurtar também funciona).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::visibility_replaces_the_deadline_without_touching_count_or_token`
  - `tests/messages.rs::visibility_replaces_the_deadline_and_keeps_count_and_token`

---

### UC-VIS-003

**Caso:** `visibilityTimeout: 0` libera a mensagem na hora  
**Então:** o `invisibleUntil` devolvido é o instante atual e o próximo `GET` a entrega.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::visibility_zero_releases_the_message_at_once_and_wakes_a_long_poll`
  - `tests/messages.rs::visibility_zero_releases_the_message_for_the_next_get`

---

### UC-VIS-004

**Caso:** O `PUT` **não** incrementa `deliveryCount` e mantém o mesmo `receiptToken` (só uma nova entrega gera outro).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::visibility_replaces_the_deadline_without_touching_count_or_token`
  - `tests/messages.rs::visibility_replaces_the_deadline_and_keeps_count_and_token`

---

### UC-VIS-005

**Caso:** Sem `receiptToken` (query) ou sem `visibilityTimeout` (corpo)  
**Então:** `400` `validation.required`. Tempo fora da faixa: `400` `validation.out-of-range`. Campo desconhecido no corpo: `400` `validation.unknown-field`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/tests.rs::missing_fields_are_reported_together`
  - `src/engine/messages/tests.rs::visibility_rejects_out_of_range_and_stale_tokens`
  - `tests/messages.rs::visibility_validates_query_and_body`

---

### UC-VIS-006

**Caso:** `PUT` com token obsoleto (mensagem reentregue)  
**Então:** `409` `message.stale-receipt`, nada muda.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::visibility_rejects_out_of_range_and_stale_tokens`
  - `tests/messages.rs::a_stale_token_is_409_and_changes_nothing`

---

### UC-VIS-007

**Caso:** `PUT` de mensagem já confirmada, vencida por `ttl` ou de tópico removido  
**Então:** `404` (`message.not-found` ou `topic.not-found`).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_message_past_its_ttl_is_not_found_for_ack_and_visibility`
  - `tests/messages.rs::a_message_past_its_ttl_cannot_be_acked_or_extended`
  - `tests/messages.rs::ack_and_visibility_after_the_topic_is_removed_are_404`
  - `src/engine/messages/tests/cluster.rs::the_registration_of_an_ack_or_a_visibility_refuses_a_message_past_its_ttl_before_the_sweep`

---

### UC-VIS-009

**Caso:** Repetir o mesmo `PUT` dá o mesmo resultado (idempotente, por substituir o valor).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::visibility_replaces_the_deadline_without_touching_count_or_token`
  - `tests/messages.rs::visibility_replaces_the_deadline_and_keeps_count_and_token`

---

### UC-VIS-010

**Caso:** Com o prazo estendido, a mensagem **não** é reentregue enquanto o novo prazo não vence.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::visibility_replaces_the_deadline_without_touching_count_or_token`
  - `tests/messages.rs::visibility_replaces_the_deadline_and_keeps_count_and_token`

---

### UC-VIS-011

**Caso:** `PUT` com `0` numa mensagem que já está no `maxDeliveries`  
**Então:** vai para a dead-letter em vez de voltar à lista de prontos.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::visibility_zero_on_an_exhausted_message_sends_it_to_the_dead_letter`
  - `src/engine/messages/tests.rs::visibility_zero_below_the_limit_just_releases_the_message`
  - `tests/messages.rs::visibility_zero_on_the_last_delivery_sends_the_message_to_the_dead_letter`

---


### UC-VIS-013

**Caso:** Mudar a invisibilidade de muitas mensagens entregues numa requisição (`POST /topics/{topic}/messages/visibility`), uma com recibo velho e uma fora da faixa  
**Então:** `200` com um resultado por item: `200` com o `id` e o novo `invisibleUntil`, `409 message.stale-receipt` e `400 validation.out-of-range` só nesses itens; a mensagem liberada com `0` é entregue de novo e as outras continuam invisíveis  
**Nível:** I  
**Testes:**
  - `tests/messages_batch.rs::a_batch_of_invisibility_changes_each_message_and_a_stale_item_fails_alone`

---


## RET: Expiração (`ttl`), limite de entregas e dead-letter

### UC-RET-001

**Caso:** Mensagem com mais de `ttl` desde a publicação é descartada, entregue ou não, e **não** vai para a dead-letter.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/index/tests.rs::the_index_only_says_when_a_ttl_check_is_worth_a_read`
  - `src/engine/messages/tests.rs::sweeping_drops_expired_messages_even_in_flight_and_not_to_the_dead_letter`
  - `src/engine/messages/tests.rs::ttl_and_the_dead_letter_work_on_messages_on_disk`
  - `tests/messages.rs::a_shorter_ttl_expires_what_is_already_stored_even_in_flight`
  - `src/engine/messages/tests/bounded.rs::the_ttl_removes_the_ready_messages_that_wait_outside_the_window`

---

### UC-RET-002

**Caso:** O prazo é `instante do ID + ttl` calculado com o `ttl` **atual** do tópico  
**Então:** reduzir o `ttl` por `PATCH` expira mensagens já guardadas.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_new_ttl_applies_to_messages_already_stored`
  - `tests/messages.rs::a_shorter_ttl_expires_what_is_already_stored_even_in_flight`

---

### UC-RET-003

**Caso:** O padrão do `ttl` (14 dias) vale na hora da conferência  
**Então:** mudar `retention.ttl.default` afeta as filas sem `ttl` próprio, e não as que o definiram.  
**Nível:** U, I  
**Testes:**
  - `src/engine/topics/tests.rs::changing_the_default_ttl_affects_the_queues_without_their_own_ttl_only`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, I.

---

### UC-RET-004

**Caso:** A expiração vale também para mensagem **invisível** (em processamento)  
**Então:** ela some, e o ack seguinte recebe `404`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::sweeping_drops_expired_messages_even_in_flight_and_not_to_the_dead_letter`
  - `tests/messages.rs::a_shorter_ttl_expires_what_is_already_stored_even_in_flight`

---

### UC-RET-005

**Caso:** O dono não entrega mensagem vencida entre duas varreduras.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::the_background_sweeper_moves_messages_without_anyone_consuming`
  - `tests/messages.rs::the_background_sweeper_moves_it_even_if_nobody_touches_the_source_queue`

---

### UC-RET-006

**Caso:** A varredura de cada nó (`retention.sweep.interval`) apaga as cópias vencidas em memória e em disco, sem propagar nada.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests.rs::lowering_max_deliveries_sends_the_ready_messages_over_the_new_limit_to_the_dead_letter`
  - `src/engine/messages/tests/cluster.rs::each_node_expires_its_own_replicas_by_ttl`
  - `tests/replication.rs::every_node_expires_its_own_copies_by_ttl_without_propagating`

---

### UC-RET-007

**Caso:** Cada mensagem expirada gera o evento `taba.message.expired` e conta em `taba.retention.expired`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::an_expired_message_raises_the_event_and_the_counters`
  - `tests/metrics.rs::redeliveries_dead_letters_and_expirations_are_counted`

---

### UC-RET-008

**Caso:** `maxDeliveries: N`  
**Então:** ao vencer a invisibilidade da N-ésima entrega sem ack, a mensagem vai para a dead-letter e a (N+1)-ésima entrega **nunca acontece**.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::after_max_deliveries_the_message_goes_to_the_dead_letter_with_the_same_id`
  - `src/engine/messages/tests.rs::an_acked_message_never_reaches_the_dead_letter`
  - `src/engine/messages/tests.rs::the_limit_counts_only_when_the_invisibility_ends_without_ack`
  - `src/engine/messages/tests.rs::ack_after_the_last_delivery_expired_finds_the_message_already_moved`
  - `src/engine/messages/tests.rs::the_background_sweeper_moves_messages_without_anyone_consuming`
  - `src/engine/messages/tests.rs::ttl_and_the_dead_letter_work_on_messages_on_disk`
  - `tests/messages.rs::the_message_goes_to_the_dead_letter_after_max_deliveries_without_ack`
  - `tests/messages.rs::an_acked_message_does_not_reach_the_dead_letter`
  - `tests/messages.rs::the_background_sweeper_moves_it_even_if_nobody_touches_the_source_queue`
  - `tests/messages.rs::the_dead_letter_receives_the_body_file_of_a_message_on_disk`

---

### UC-RET-009

**Caso:** Na dead-letter a mensagem mantém o **mesmo `id`**, com `deliveryCount: 0`, `invisibleUntil` zerado, `deadLetteredAt` e `deadLetterReason: max-deliveries`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::after_max_deliveries_the_message_goes_to_the_dead_letter_with_the_same_id`
  - `tests/messages.rs::the_message_goes_to_the_dead_letter_after_max_deliveries_without_ack`

---

### UC-RET-010

**Caso:** A mensagem na dead-letter cai no mesmo bloco e nos mesmos nós da mensagem original (mesmo `id`).  
**Nível:** U, C  
**Testes:**
  - `src/core/ring/tests.rs::the_dead_letter_copy_falls_in_the_same_block_and_nodes_as_the_original`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C.

---

### UC-RET-011

**Caso:** O movimento para a dead-letter é **uma operação** de registro + commit (cria na dead-letter e remove da fila de origem). Falha antes do quórum  
**Então:** rollback, a mensagem segue na fila e o dono tenta de novo na próxima volta.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::the_owner_queues_the_dead_letter_move_once_and_can_try_again_after_a_failure`

---

### UC-RET-012

**Caso:** A dead-letter não tem definição própria  
**Então:** não há linha na tabela `topics` e as configurações são as da fila de origem.  
**Nível:** I  
**Testes:**
  - `src/engine/topics/tests.rs::the_dead_letter_is_derived_from_its_queue_and_never_stored`

---

### UC-RET-013

**Caso:** A dead-letter não tem dead-letter  
**Então:** a mensagem lá só sai por ack ou por `ttl` (contado de `deadLetteredAt`).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::the_dead_letter_has_no_dead_letter_and_its_ttl_counts_from_deadlettering`
  - `tests/messages.rs::the_dead_letter_never_has_its_own_dead_letter`

---

### UC-RET-014

**Caso:** A dead-letter é um tópico comum para consumo, ack e publicação  
**Então:** dá para devolver uma mensagem corrigida à fila de origem.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::the_dead_letter_message_can_be_published_back_to_the_source`
  - `tests/messages.rs::a_corrected_message_can_be_published_back_and_the_dead_one_acked`

---

### UC-RET-015

**Caso:** O sufixo da dead-letter é configurável (`topics.dead-letter.suffix`) e passa a ser o nome reservado.  
**Nível:** U, I  
**Testes:**
  - `src/engine/topics/tests.rs::the_dead_letter_suffix_is_configurable_and_becomes_the_reserved_name`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, I.

---

### UC-RET-016

**Caso:** A dead-letter nunca é destino de um distribuidor, mesmo que o nome comece com o prefixo.  
**Nível:** I  
**Testes:**
  - `tests/messages.rs::a_distributor_never_copies_into_a_dead_letter`

---

### UC-RET-017

**Caso:** O `GET` na dead-letter não conta como consumidor da fila volátil de origem.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_get_on_the_dead_letter_does_not_count_as_a_consumer`

---

### UC-RET-018

**Caso:** Cada mensagem enviada à dead-letter gera o evento `taba.message.dead_lettered` (fila, ID, `deliveryCount`) e conta em `taba.delivery.dead_lettered`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::a_dead_lettered_message_raises_the_event_and_the_counters`
  - `tests/metrics.rs::redeliveries_dead_letters_and_expirations_are_counted`

---


## DST: Tópico Distribuidor

### UC-DST-001

**Caso:** Publicar num distribuidor copia a mensagem para **cada** fila cujo nome começa com um dos prefixos  
**Então:** `200` `DistributorPublishResponse` com `matched` e uma entrada em `deliveries` por fila, cada cópia com `id` próprio.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_distributor_copies_the_message_to_every_matching_queue`
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`

---

### UC-DST-002

**Caso:** Cada cópia é independente  
**Então:** o mesmo conteúdo e `contentType`, `id` diferente, e consumo e ack de uma não afetam as outras.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_distributor_copies_the_message_to_every_matching_queue`
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`

---

### UC-DST-003

**Caso:** Nenhuma fila casa  
**Então:** `200` com `matched: 0` e `deliveries: []`, a mensagem é descartada, e o evento `taba.distributor.no_target` é registrado.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_distributor_copies_the_message_to_every_matching_queue`
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`

---

### UC-DST-004

**Caso:** Uma fila que casa com **dois ou mais prefixos do mesmo** distribuidor recebe **uma** cópia.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/distributor.rs::a_queue_matching_two_prefixes_of_one_distributor_gets_one_copy`

---

### UC-DST-005

**Caso:** Uma fila que casa com prefixos de **distribuidores diferentes** recebe uma cópia de cada publicação em cada um.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/distributor.rs::distributors_with_the_same_prefix_each_send_a_copy_and_never_to_a_distributor`

---

### UC-DST-006

**Caso:** Só filas são destino  
**Então:** um distribuidor nunca recebe cópia (sem laços).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/distributor.rs::distributors_with_the_same_prefix_each_send_a_copy_and_never_to_a_distributor`

---

### UC-DST-007

**Caso:** O casamento é feito na hora da publicação  
**Então:** uma fila criada depois só recebe o que for publicado depois.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/distributor.rs::the_match_is_made_when_publishing_and_a_new_prefix_counts_from_then_on`

---

### UC-DST-009

**Caso:** Cópia sem `groupId` para uma fila FIFO falha só naquela fila, com `validation.group-id-required` no item; as outras cópias seguem.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_distributor_copy_to_a_fifo_queue_without_group_fails_only_that_queue`
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`

---

### UC-DST-010

**Caso:** O `groupId` e o `deduplicationId` informados vão para todas as cópias; sem `deduplicationId`, cada cópia usa o hash do corpo.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/distributor.rs::the_group_and_the_deduplication_key_go_to_every_copy`

---

### UC-DST-011

**Caso:** Com `topics.distributor.max-targets` definido e a publicação casando mais filas  
**Então:** `422` `distributor.too-many-targets`, e **nenhuma** cópia é feita. Sem o teto, não há limite.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_distributor_over_max_targets_refuses_the_whole_publication`
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`
  - `tests/messages.rs::max_targets_refuses_the_whole_publication`

---

### UC-DST-012

**Caso:** Num distribuidor vale o `message.max-bytes` geral, e as cópias não são conferidas de novo contra o `maxMessageBytes` de cada fila.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/distributor.rs::a_distributor_checks_the_general_size_and_not_that_of_each_queue`

---

### UC-DST-013

**Caso:** O `PATCH` de `prefixes` vale a partir do commit, só para publicações posteriores.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/distributor.rs::the_match_is_made_when_publishing_and_a_new_prefix_counts_from_then_on`

---

### UC-DST-014

**Caso:** O distribuidor não guarda mensagens  
**Então:** não há mensagem em memória nem em disco para ele, e nenhuma lista de prontos.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/distributor.rs::a_distributor_keeps_no_message_and_has_no_ack`

---

### UC-DST-015

**Caso:** Não há ordem entre as filas destino. O teste não pode exigir ordem.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/distributor.rs::a_queue_matching_two_prefixes_of_one_distributor_gets_one_copy`
  - `src/engine/messages/tests/distributor.rs::distributors_with_the_same_prefix_each_send_a_copy_and_never_to_a_distributor`

---

### UC-DST-016

**Caso:** `GET` e ack num distribuidor  
**Então:** `409` `topic.wrong-type`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/distributor.rs::a_distributor_keeps_no_message_and_has_no_ack`

---

### UC-DST-017

**Caso:** A permissão `publish` é conferida só no distribuidor; as filas destino não são conferidas de novo (nem os prefixos do token).  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::publishing_to_a_distributor_checks_only_the_distributor`

---

### UC-DST-018

**Caso:** As métricas do distribuidor são só `received`, `copies` e `copyErrors` (as de fila se aplicam às filas destino).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::a_distributor_raises_no_target_and_partial_and_counts_its_copies`
  - `tests/topic_stats.rs::a_distributor_only_shows_what_it_received_copied_and_failed_to_copy`

---

### UC-DST-019

**Caso:** Um distribuidor ganha um alvo exato (`POST /topics/{topic}/targets`): uma fila ou outro distribuidor e a regra (`all`, `exact`, `topic`, `headers`)  
**Então:** o alvo aparece em `targets` do tópico; adicionar o mesmo de novo não muda nada; `DELETE` com o mesmo corpo o remove; um campo errado é `400` com o nome dele, um destino que não existe é `404`, uma fila não tem alvos (`validation.not-applicable`); no cluster o alvo chega a todos os nós pelas definições ([09](09-topicos.md#alvos-exatos-de-um-distribuidor))  
**Nível:** U, I, C  
**Testes:**
  - `src/core/routing/tests.rs::a_target_round_trips_through_its_json_and_bad_fields_are_named`
  - `tests/routing.rs::a_target_is_added_once_listed_with_the_topic_and_removed`
  - `tests/routing.rs::a_bad_target_is_refused_naming_the_field`
  - `tests/routing.rs::a_target_added_on_one_node_routes_on_every_node`
  - `src/cluster/backup/tests.rs::the_exact_targets_of_a_distributor_go_to_the_backup_and_come_back`

---

### UC-DST-020

**Caso:** Uma publicação num distribuidor leva `routingKey` e `routingHeaders`  
**Então:** ela chega aos prefixos e aos alvos cuja regra casa: `all` sempre, `exact` a mesma chave, `topic` palavras separadas por `.` com `*` uma palavra e `#` zero ou mais, `headers` todos ou algum dos cabeçalhos do alvo; uma chave acima de 255 bytes é `400` ([10](10-publicacao.md#roteamento-por-chave))  
**Nível:** U, I, C  
**Testes:**
  - `src/core/routing/tests.rs::star_is_one_word_and_hash_is_zero_or_more`
  - `src/core/routing/tests.rs::each_rule_reads_what_it_needs_from_the_publication`
  - `tests/routing.rs::a_publication_reaches_the_targets_its_routing_key_and_headers_match`
  - `tests/routing.rs::a_target_added_on_one_node_routes_on_every_node`

---

### UC-DST-021

**Caso:** Um alvo de um distribuidor é outro distribuidor  
**Então:** a publicação é roteada de novo pelos alvos do segundo, com a mesma chave (até 8 níveis, cada fila uma vez); um alvo que fecharia um ciclo é `400 validation.failed` ([09](09-topicos.md#alvos-exatos-de-um-distribuidor))  
**Nível:** I  
**Testes:**
  - `tests/routing.rs::a_chain_of_distributors_routes_again_and_a_cycle_is_refused`

---

### UC-DST-022

**Caso:** Um alvo é adicionado enquanto um membro do cluster roda uma versão anterior  
**Então:** `409 cluster.conflict` com `Retry-After: 5` e nada muda, porque o membro anterior descartaria os alvos da sua cópia da definição; um membro cuja versão ainda não é conhecida é consultado na hora ([09](09-topicos.md#alvos-exatos-de-um-distribuidor))  
**Nível:** C  
**Testes:**
  - `tests/routing.rs::targets_wait_until_every_node_runs_the_version_that_knows_them`

---


## VOL: Fila volátil e nó gestor

### UC-VOL-001

**Caso:** Fila volátil sem nenhum `GET` por `idleTimeout` segundos é excluída, com as mensagens e a dead-letter, e o evento `taba.volatile.deleted` é registrado.  
**Nível:** I, C  
**Testes:**
  - `src/engine/messages/tests.rs::an_idle_volatile_queue_is_deleted_with_its_messages_and_dead_letter`
  - `src/engine/messages/tests.rs::persistent_queues_and_distributors_are_never_deleted_for_idleness`
  - `tests/volatile.rs::a_queue_without_consumers_is_deleted_by_the_sweeper_and_a_get_postpones_it`
  - `tests/volatile.rs::an_ordinary_queue_never_expires`
  - `tests/volatile_cluster.rs::the_manager_asks_every_node_and_deletes_only_when_none_had_a_get`

---

### UC-VOL-002

**Caso:** O relógio começa na **criação**  
**Então:** o prazo é `max(createdAt, último GET em qualquer nó) + idleTimeout`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/tests.rs::an_idle_volatile_queue_is_deleted_with_its_messages_and_dead_letter`
  - `src/engine/messages/tests.rs::the_clock_runs_from_the_creation_and_is_reset_by_each_get`
  - `src/engine/messages/tests.rs::a_recreated_queue_does_not_inherit_the_last_get_of_the_old_one`
  - `tests/volatile.rs::a_queue_without_consumers_is_deleted_by_the_sweeper_and_a_get_postpones_it`

---

### UC-VOL-003

**Caso:** **Qualquer** `GET` conta como consumidor (com ou sem mensagem, com ou sem long polling), e o instante é registrado no **início** da chamada.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::any_get_counts_with_or_without_messages_and_a_long_poll_counts_from_its_start`
  - `tests/volatile.rs::a_queue_without_consumers_is_deleted_by_the_sweeper_and_a_get_postpones_it`

---

### UC-VOL-004

**Caso:** Publicar **não** conta como consumidor  
**Então:** uma fila volátil só com produtores é excluída, e as mensagens se perdem.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::publishing_does_not_count_as_a_consumer`
  - `tests/volatile.rs::publishing_and_reading_the_dead_letter_do_not_keep_a_volatile_queue_alive`

---

### UC-VOL-005

**Caso:** O `GET` na dead-letter da fila volátil não conta como consumidor.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_get_on_the_dead_letter_does_not_count_as_a_consumer`
  - `tests/volatile.rs::publishing_and_reading_the_dead_letter_do_not_keep_a_volatile_queue_alive`

---

### UC-VOL-006

**Caso:** O gestor é o nó primário do hash do `id` do tópico no anel; qualquer nó chega ao mesmo gestor a partir das tabelas de tópicos e de membros.  
**Nível:** U, C  
**Testes:**
  - `tests/volatile_cluster.rs::the_manager_asks_every_node_and_deletes_only_when_none_had_a_get`
  - `tests/volatile_cluster.rs::many_queues_are_managed_by_different_nodes_and_all_expire`

---

### UC-VOL-007

**Caso:** A lista de tópicos gerenciados é derivada, não guardada  
**Então:** cada nó a calcula localmente e ela muda sozinha com a tabela de membros ou de tópicos.  
**Nível:** U, C  
**Testes:**
  - `tests/volatile_cluster.rs::the_managed_set_is_derived_from_the_table_and_a_new_node_manages_only_once_ready`

---

### UC-VOL-008

**Caso:** No vencimento o gestor pergunta a **todos os nós** (`GET /cluster/topics/{id}/idle`) há quanto tempo foi o último `GET`; cada nó responde uma duração decorrida, não um instante.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::the_manager_asks_every_node_and_deletes_only_when_none_had_a_get`

---

### UC-VOL-009

**Caso:** Se algum nó teve `GET` mais recente que o `idleTimeout`, a fila **não** é excluída  
**Então:** o gestor reagenda para `idleTimeout` menos a menor duração recebida.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::the_manager_asks_every_node_and_deletes_only_when_none_had_a_get`

---

### UC-VOL-010

**Caso:** Se algum nó não responde, o gestor **não exclui** e tenta de novo depois de `topics.volatile.idle-check.retry-interval`; o evento `taba.volatile.check_blocked` é registrado.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::a_node_that_does_not_answer_or_a_manager_that_is_down_keeps_the_queue_alive`

---

### UC-VOL-011

**Caso:** Um nó sem registro de `GET` para o tópico (subiu agora ou reiniciou) responde o tempo desde que subiu, com `sinceStart: true`  
**Então:** um reinício só pode **adiar** a exclusão.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::the_idle_route_answers_a_duration_and_says_when_it_counts_from_the_start`

---

### UC-VOL-012

**Caso:** A exclusão usa o registro + commit de todos os nós com o `id` do tópico (`expectedId`)  
**Então:** uma fila excluída e **recriada** no meio do caminho não é apagada por engano.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests.rs::a_recreated_queue_is_not_deleted_by_the_old_deadline`

---

### UC-VOL-013

**Caso:** Corrida residual  
**Então:** um `GET` depois da verificação final e antes do commit recebe `404`, ou recria a fila (com `autoCreate`) com `id` novo e sem as mensagens antigas.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests.rs::a_get_after_the_final_deletion_is_not_found_or_recreates_an_empty_queue_with_a_new_id`

---

### UC-VOL-014

**Caso:** Um consumidor com mensagem invisível recebe `404` ao tentar o ack depois da exclusão.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::an_ack_after_the_queue_was_deleted_is_not_found`

---

### UC-VOL-015

**Caso:** Gestor fora do ar e ainda não desregistrado  
**Então:** nenhuma fila dele é excluída; a fila continua recebendo mensagens e consumidores. Desregistrado o nó, o novo gestor assume.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::a_node_that_does_not_answer_or_a_manager_that_is_down_keeps_the_queue_alive`

---

### UC-VOL-016

**Caso:** Entrada de nó  
**Então:** o nó novo só gerencia depois de ficar pronto; até lá nenhuma fila desse trecho do anel é excluída. Os nós existentes abandonam as filas cuja posição passou ao novo.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::the_managed_set_is_derived_from_the_table_and_a_new_node_manages_only_once_ready`

---

### UC-VOL-017

**Caso:** Saída de nó (commit do desregistro)  
**Então:** o novo primário das posições do nó removido assume as filas voláteis dele, sem transferir estado.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::when_the_manager_leaves_the_new_primary_of_its_positions_takes_over`

---

### UC-VOL-018

**Caso:** Falha no registro de nó e retorno de nó excluído  
**Então:** o conjunto de filas gerenciadas de cada nó volta ao anterior. Tópico criado ou excluído atualiza o conjunto ao aplicar o commit.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::the_managed_set_of_every_node_goes_back_when_the_excluded_node_returns`

---

### UC-VOL-019

**Caso:** Ao assumir uma fila, o novo gestor faz **imediatamente** a consulta de ociosidade e calcula o prazo real; muitas filas trocando de gestor espalham as consultas no tempo (`topics.volatile.takeover.jitter`).  
**Nível:** C  
**Testes:**
  - `src/cluster/volatile/tests.rs::the_takeover_delay_is_stable_per_queue_and_spreads_the_queries_inside_the_window`

---

### UC-VOL-020

**Caso:** Exclusão em andamento durante a troca de gestor  
**Então:** as duas tentativas são inofensivas (a segunda é rejeitada sem efeito pelo `id`).  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests.rs::a_get_after_the_final_deletion_is_not_found_or_recreates_an_empty_queue_with_a_new_id`

---

### UC-VOL-021

**Caso:** `PATCH` de `idleTimeout` vale na próxima verificação; `volatile` e o tipo são imutáveis.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::patching_the_idle_timeout_applies_to_the_next_check`
  - `tests/volatile.rs::volatile_and_the_type_are_immutable_but_the_idle_timeout_can_change`

---

### UC-VOL-022

**Caso:** Uma fila FIFO pode ser volátil, com as mesmas regras.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_fifo_queue_can_be_volatile`

---

### UC-VOL-023

**Caso:** Exclusões de filas voláteis e mudanças de membros podem correr em paralelo, sem espera entre elas.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::many_queues_are_managed_by_different_nodes_and_all_expire`

---


## FIF: Fila FIFO

### UC-FIF-001

**Caso:** `fifo` é imutável  
**Então:** `PATCH` com `fifo` responde `400` `validation.immutable-field`. Um distribuidor não pode ser FIFO (`400` `validation.not-applicable`).  
**Nível:** I  
**Testes:**
  - `tests/fifo.rs::fifo_is_immutable_works_with_auto_create_on_a_single_node`

---

### UC-FIF-002

**Caso:** Publicar numa FIFO sem `groupId`  
**Então:** `400` `validation.group-id-required`. `groupId` inválido: `400`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/tests.rs::a_fifo_queue_requires_the_group_id`
  - `src/engine/messages/tests.rs::a_fifo_publish_needs_a_group_and_says_whether_it_was_a_duplicate`
  - `tests/fifo.rs::publishing_needs_a_group_and_a_repeat_is_a_200_with_the_original_id`
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`
  - `tests/messages.rs::group_and_deduplication_ids_are_validated`

---

### UC-FIF-003

**Caso:** Publicar com `groupId` válido  
**Então:** `201` `PublishResponse` com `id` e `duplicate: false`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_fifo_publish_needs_a_group_and_says_whether_it_was_a_duplicate`
  - `tests/fifo.rs::publishing_needs_a_group_and_a_repeat_is_a_200_with_the_original_id`

---

### UC-FIF-004

**Caso:** Publicação duplicada (mesmo grupo, mesmo `deduplicationId`, dentro da janela)  
**Então:** `200` (não `201`) com o `id` da **original** e `duplicate: true`, e nenhuma mensagem nova é criada.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_repeated_publish_in_the_window_returns_the_original_and_creates_nothing`
  - `tests/fifo.rs::publishing_needs_a_group_and_a_repeat_is_a_200_with_the_original_id`

---

### UC-FIF-005

**Caso:** Sem `deduplicationId`, vale o SHA-256 dos **bytes** do corpo, em hexadecimal; o `contentType` não entra no hash. Duas mensagens idênticas no mesmo grupo viram uma só.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/tests.rs::without_a_deduplication_id_the_sha256_of_the_body_is_the_key`
  - `tests/fifo.rs::the_body_hash_is_the_default_key_the_scope_is_the_group_and_the_window_ends`

---

### UC-FIF-006

**Caso:** O `deduplicationId` é devolvido no `GET` (o informado ou o hash).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_repeated_publish_in_the_window_returns_the_original_and_creates_nothing`
  - `tests/fifo.rs::publishing_needs_a_group_and_a_repeat_is_a_200_with_the_original_id`

---

### UC-FIF-007

**Caso:** Depois da janela (`fifo.dedup.window`, padrão 300 s, contada do instante do ID da original), a mesma chave cria uma mensagem nova.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::the_window_ends_and_the_scope_is_the_group`
  - `tests/fifo.rs::the_body_hash_is_the_default_key_the_scope_is_the_group_and_the_window_ends`

---

### UC-FIF-008

**Caso:** O escopo é o grupo  
**Então:** o mesmo `deduplicationId` em grupos diferentes **não** é duplicata.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::the_window_ends_and_the_scope_is_the_group`
  - `tests/fifo.rs::the_body_hash_is_the_default_key_the_scope_is_the_group_and_the_window_ends`

---

### UC-FIF-009

**Caso:** Duas publicações simultâneas com a mesma chave são serializadas pelo primário  
**Então:** a segunda espera. Se a primeira commitou, devolve o mesmo `id`; se sofreu rollback, segue como nova.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::simultaneous_publications_with_the_same_key_create_one_message`

---

### UC-FIF-010

**Caso:** Repetir uma publicação que deu `502` ou `504` é seguro  
**Então:** o primário deduplica e a duplicata devolve o `id` da original.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`

---

### UC-FIF-011

**Caso:** A deduplicação continua valendo **depois do ack** da original, enquanto a janela não passa (a linha com `deleteAt` ainda existe).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::an_ack_leaves_a_short_row_that_keeps_deduplicating_and_is_invisible_to_everything_else`
  - `tests/fifo.rs::deduplication_still_holds_after_the_ack`

---

### UC-FIF-012

**Caso:** A mensagem seguinte de um grupo só é entregue depois do **ack** da anterior (ou da saída dela por `ttl` ou dead-letter).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::the_next_message_of_a_group_waits_for_the_ack_of_the_previous_one`
  - `tests/fifo.rs::one_message_in_flight_per_group_in_order_and_groups_in_parallel`

---

### UC-FIF-013

**Caso:** Grupos diferentes andam em paralelo  
**Então:** com dois grupos livres, o `GET` entrega uma mensagem de cada.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::different_groups_go_in_parallel_and_a_batch_never_has_two_of_the_same_group`
  - `tests/fifo.rs::one_message_in_flight_per_group_in_order_and_groups_in_parallel`

---

### UC-FIF-014

**Caso:** Cada mensagem do lote do `GET` vem de um grupo **diferente**; nunca duas do mesmo grupo no mesmo lote.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/index/tests.rs::with_a_zero_visibility_the_group_is_free_again_after_the_batch`
  - `src/engine/messages/tests.rs::different_groups_go_in_parallel_and_a_batch_never_has_two_of_the_same_group`
  - `tests/fifo.rs::one_message_in_flight_per_group_in_order_and_groups_in_parallel`

---

### UC-FIF-015

**Caso:** Dentro do grupo a ordem de entrega é a ordem do `id`. Um produtor que publica em sequência (espera a resposta) tem a ordem preservada; produtores concorrentes ficam na ordem em que chegam ao primário.  
**Nível:** I, C  
**Testes:**
  - `src/engine/messages/tests.rs::inside_a_group_the_order_is_the_id_and_among_free_groups_the_oldest_head_wins`
  - `tests/fifo.rs::one_message_in_flight_per_group_in_order_and_groups_in_parallel`
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`

---

### UC-FIF-016

**Caso:** Reentrega  
**Então:** vencida a invisibilidade sem ack, a **mesma** mensagem volta como cabeça do grupo (`deliveryCount` sobe) e o grupo volta a ser livre; a ordem se mantém.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/index/tests.rs::a_group_is_freed_by_the_end_of_the_invisibility_the_ack_or_the_expiry_of_the_head`
  - `src/engine/messages/tests.rs::an_expired_or_released_head_comes_back_first_and_the_order_holds`

---

### UC-FIF-017

**Caso:** `PUT .../visibility` com `0` na cabeça libera o grupo, como um vencimento.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::an_expired_or_released_head_comes_back_first_and_the_order_holds`

---

### UC-FIF-018

**Caso:** O ack da cabeça libera o grupo, e a mensagem seguinte entra na lista de prontos.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/index/tests.rs::a_group_is_freed_by_the_end_of_the_invisibility_the_ack_or_the_expiry_of_the_head`
  - `src/engine/messages/tests.rs::the_next_message_of_a_group_waits_for_the_ack_of_the_previous_one`
  - `tests/fifo.rs::one_message_in_flight_per_group_in_order_and_groups_in_parallel`

---

### UC-FIF-019

**Caso:** Entre grupos livres vale a cabeça mais antiga; a entrega justa por faixas **não** vale na FIFO.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/index/tests.rs::the_fifo_list_has_one_entry_per_free_group_the_oldest_head_first`
  - `src/engine/messages/tests.rs::inside_a_group_the_order_is_the_id_and_among_free_groups_the_oldest_head_wins`

---

### UC-FIF-020

**Caso:** A lista de prontos tem uma entrada por grupo livre (a cabeça), ordenada pelo ID; um grupo com mensagem em voo não está na lista.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::the_fifo_list_has_one_entry_per_free_group_the_oldest_head_first`
  - `src/engine/messages/tests.rs::inside_a_group_the_order_is_the_id_and_among_free_groups_the_oldest_head_wins`

---

### UC-FIF-021

**Caso:** `maxDeliveries` atingido pela cabeça  
**Então:** vai para a dead-letter e o grupo segue com a próxima; a ordem das restantes é mantida. A dead-letter de uma FIFO **não é FIFO**.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::the_head_over_max_deliveries_goes_to_the_dead_letter_and_the_group_goes_on`
  - `src/engine/messages/tests.rs::a_message_that_went_to_the_dead_letter_still_deduplicates_in_the_window`
  - `tests/fifo.rs::the_dead_letter_of_a_fifo_is_a_common_queue`

---

### UC-FIF-022

**Caso:** A cabeça vencida por `ttl` é descartada e o grupo é liberado para a próxima.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/index/tests.rs::a_group_is_freed_by_the_end_of_the_invisibility_the_ack_or_the_expiry_of_the_head`
  - `src/engine/messages/tests.rs::a_head_past_its_ttl_is_dropped_and_the_group_is_freed`

---

### UC-FIF-023

**Caso:** A posição no anel é `hash(id do tópico + ":" + groupId)`  
**Então:** todas as mensagens de um grupo caem no mesmo bloco, com o mesmo primário e as mesmas réplicas; grupos diferentes têm posições diferentes.  
**Nível:** U  
**Testes:**
  - `src/core/ring/tests.rs::a_fifo_group_has_one_position_for_all_its_messages`

---

### UC-FIF-024

**Caso:** Recriar o tópico (outro `id`) muda a posição dos grupos.  
**Nível:** U  
**Testes:**
  - `src/core/ring/tests.rs::recreating_a_fifo_topic_moves_its_groups_in_the_ring`

---

### UC-FIF-025

**Caso:** A dead-letter de uma FIFO usa o `id` da fila de origem (e o `groupId`) para a posição, para o movimento continuar sendo uma operação só.  
**Nível:** U, C  
**Testes:**
  - `tests/fifo_cluster.rs::the_dead_letter_of_a_fifo_stays_in_the_block_of_the_group`

---

### UC-FIF-026

**Caso:** O nó que recebe a publicação a repassa ao **primário do grupo**, que coordena (gera o ID, confere a deduplicação, faz o registro + commit). Se o próprio nó é o primário, não há repasse.  
**Nível:** C  
**Testes:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`

---

### UC-FIF-027

**Caso:** ID monotônico por grupo  
**Então:** `max(agora, último ID do grupo + 1)`, usando os bits de contador do GUID v7 no mesmo milissegundo; com o relógio do primário atrasado, os IDs ainda crescem.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::the_id_of_a_group_keeps_growing_even_if_the_clock_of_the_new_primary_is_behind`

---

### UC-FIF-028

**Caso:** O primário recalcula o dono do grupo ao receber a publicação repassada  
**Então:** se não for ele, responde `421` `fifo.misdirected`; o nó que repassa tenta de novo (relê a própria tabela), até `fifo.forward.max-attempts`, e esgotado o cliente recebe `503` `fifo.primary-unavailable` com `Retry-After`.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::a_node_that_is_not_the_primary_of_the_group_answers_421`

---

### UC-FIF-029

**Caso:** O primário do grupo ainda em sincronização (nó novo)  
**Então:** as publicações do grupo respondem `503` com `Retry-After`; o primário antigo **não** coordena.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::the_ack_line_lives_in_every_node_and_a_new_primary_only_coordinates_once_ready`

---

### UC-FIF-030

**Caso:** Primário fora do ar e ainda não desregistrado  
**Então:** as publicações do grupo respondem `503` até o desregistro.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::a_primary_or_a_secondary_that_is_down_but_still_in_the_table_stops_the_group`

---

### UC-FIF-031

**Caso:** O quórum de escrita, de entrega e de ack **sempre inclui o primário e o secundário**, e nunca fica abaixo de 2; `write.quorum` maior que 2 também os inclui.  
**Nível:** U, C  
**Testes:**
  - `tests/fifo_cluster.rs::a_primary_or_a_secondary_that_is_down_but_still_in_the_table_stops_the_group`

---

### UC-FIF-032

**Caso:** Secundário fora do ar e ainda não desregistrado  
**Então:** escrita, entrega e ack do grupo respondem `503`, mesmo com o terciário saudável; some quando ele é desregistrado.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::a_primary_or_a_secondary_that_is_down_but_still_in_the_table_stops_the_group`

---

### UC-FIF-033

**Caso:** Failover sem reordenação  
**Então:** o primário confirma `m1`, libera `m2`, e cai; o novo primário (o secundário) já tem o ack de `m1`, e o consumidor **não** vê `m1, m2, m1`.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::when_the_primary_leaves_the_secondary_takes_the_group_without_reordering_or_forgetting`

---

### UC-FIF-034

**Caso:** O novo primário herda a deduplicação sem perda (os registros existem em todos os nós).  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::when_the_primary_leaves_the_secondary_takes_the_group_without_reordering_or_forgetting`

---

### UC-FIF-035

**Caso:** Ao assumir um bloco, o novo primário refaz por grupo a cabeça, o estado livre ou ocupado (grupo com invisível no futuro entra ocupado) e a base do ID monotônico.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::when_the_primary_leaves_the_secondary_takes_the_group_without_reordering_or_forgetting`

---

### UC-FIF-036

**Caso:** O ack na FIFO **não apaga a linha**  
**Então:** grava `deleteAt` (= instante do ID + `fifo.dedup.window`) e apaga o corpo (`.body` e a cópia em memória) e os metadados de entrega; a linha curta mantém `id`, posição, `group_id`, `deduplicationId` e `deleteAt`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::an_ack_leaves_a_short_row_that_keeps_deduplicating_and_is_invisible_to_everything_else`
  - `src/storage/messages/tests.rs::a_tombstone_keeps_a_short_row_and_drops_the_body`
  - `src/storage/messages/tests.rs::a_tombstone_works_for_a_message_that_had_no_row`

---

### UC-FIF-037

**Caso:** Se `deleteAt` já passou no ack, a linha é apagada na hora, como na fila comum. O mesmo vale para a mensagem que vai à dead-letter.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::an_ack_after_the_window_deletes_the_row_at_once`

---

### UC-FIF-038

**Caso:** A linha com `deleteAt` existe em todos os nós, replicada pelo registro + commit do ack, decidido por quórum.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::the_ack_line_lives_in_every_node_and_a_new_primary_only_coordinates_once_ready`

---

### UC-FIF-039

**Caso:** A varredura de cada nó apaga as linhas vencidas pelo índice de `deleteAt` a cada `retention.sweep.interval`, sem propagar nada.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::the_sweep_deletes_the_rows_whose_delete_at_passed`
  - `src/storage/messages/tests.rs::sweeping_deletes_only_the_rows_whose_delete_at_passed`

---

### UC-FIF-040

**Caso:** A linha com `deleteAt` é ignorada pela lista de prontos, pelos contadores de fila e de grupo, por `depth`, pelo `ttl`, pelo `MIN(id)` de `oldestMessageAt`, pelo `GET`, pelo `PUT .../visibility` e por um segundo ack (que respondem como mensagem inexistente). Só a deduplicação e a varredura a enxergam.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/tests.rs::an_ack_leaves_a_short_row_that_keeps_deduplicating_and_is_invisible_to_everything_else`

---

### UC-FIF-041

**Caso:** A listagem de IDs e o stream de mensagens do bloco incluem a linha com `deleteAt`, **sem corpo**, e o banco de eventos grava o `deleteAt` de forma idempotente.  
**Nível:** C  
**Testes:**
  - `src/cluster/protocol/tests.rs::the_short_line_of_a_confirmed_fifo_message_travels_without_a_body`
  - `src/storage/messages/tests.rs::the_short_fifo_row_is_listed_with_its_delete_at`
  - `tests/fifo_cluster.rs::the_ack_line_lives_in_every_node_and_a_new_primary_only_coordinates_once_ready`

---

### UC-FIF-042

**Caso:** `autoCreate` aceita `fifo=true`, com qualquer `replication.factor` (UC-CNS-037).  
**Nível:** I, C  
**Testes:**
  - `tests/fifo.rs::fifo_is_immutable_works_with_auto_create_on_a_single_node`
  - `tests/fifo_cluster.rs::auto_create_accepts_fifo_with_any_replication_factor`

---

### UC-FIF-043

**Caso:** Um distribuidor com FIFO entre os destinos mantém a ordem por grupo em cada fila (cada cópia é coordenada pelo primário do grupo da fila destino).  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests.rs::a_distributor_copy_without_a_group_fails_only_that_fifo_queue`
  - `tests/fifo_cluster.rs::a_distributor_keeps_the_order_by_group_in_a_fifo_target`

---

### UC-FIF-044

**Caso:** Métricas e condições da FIFO  
**Então:** `taba.fifo.deduplicated`, `taba.fifo.forward` (`ok`, `misdirected`, `error`), `taba.fifo.groups.busy`, evento `taba.message.deduplicated`, e a condição `group-stalled` quando a cabeça passa de `stats.topics.group-stalled-deliveries` entregas sem ack.  
**Nível:** I, C  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::a_deduplicated_publication_raises_the_event_and_the_counters`
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`
  - `tests/topic_stats.rs::group_stalled_fires_when_a_fifo_head_is_delivered_too_often_without_ack`

---

### UC-FIF-045

**Caso:** A condição `noisy-group` indica o grupo quente de uma FIFO.  
**Nível:** I  
**Testes:**
  - `tests/topic_stats.rs::noisy_group_points_at_the_hot_group_of_a_fifo_queue`

---

### UC-FIF-048

**Caso:** A fila FIFO **durante a restauração**
**Então:** recebe mensagens e não as entrega até o status ser **restaurado do disco**; as filas comuns não ficam retidas.
**Nível:** C
**Testes:**
  - `src/engine/messages/tests/hold.rs::a_held_fifo_queue_receives_and_does_not_deliver_until_it_is_released`
  - `tests/restore_vote.rs::the_cluster_waits_for_the_expected_nodes_then_the_vote_restores_it_and_releases_the_fifo`

---

### UC-FIF-049

**Caso:** O **gerador de IDs** da vida nova
**Então:** começa acima da **marca d'água** (o maior `id` das vidas antigas, no manifesto de cada uma e anunciada entre os nós): os `id` novos são maiores que os antigos e nenhum `id` já devolvido a um produtor muda.
**Nível:** C
**Testes:**
  - `src/core/id/tests.rs::a_generator_with_a_floor_never_goes_below_it_and_reports_its_watermark`
  - `src/engine/messages/tests/hold.rs::the_ids_of_the_new_life_start_above_the_watermark_of_the_old_ones`
  - `tests/restore_vote.rs::the_release_discards_what_the_fifo_accepted_that_repeats_a_restored_key_and_ids_start_above_the_watermark`

---

### UC-FIF-050

**Caso:** Mensagens novas durante a restauração
**Então:** vão para a **lista provisória** do primário do grupo, com um `id` normal, e **nada é deduplicado**: toda publicação é aceita, inclusive a que repete uma chave.
**Nível:** C
**Testes:**
  - `src/engine/messages/tests/hold.rs::while_held_nothing_is_deduplicated_and_the_duplicate_answer_never_comes`
  - `tests/restore_vote.rs::the_release_discards_what_the_fifo_accepted_that_repeats_a_restored_key_and_ids_start_above_the_watermark`

---

### UC-FIF-051

**Caso:** A **liberação**
**Então:** o primário deduplica a lista provisória contra as chaves restauradas e dentro da própria lista, em ordem de `id`; descarta as duplicatas (um ack nos donos, sem recibo) e só então libera a entrega.
**Nível:** C
**Testes:**
  - `src/engine/messages/tests/hold.rs::the_release_lists_as_duplicates_what_repeats_a_restored_key_or_an_earlier_publication`
  - `tests/restore_vote.rs::the_release_discards_what_the_fifo_accepted_that_repeats_a_restored_key_and_ids_start_above_the_watermark`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-FIF-052

**Caso:** O produtor de uma mensagem que é descartada como duplicata na liberação
**Então:** havia recebido `duplicate=false` (exceção aceita; PRB-063 para o limite da janela).
**Nível:** C
**Testes:**
  - `tests/restore_vote.rs::the_release_discards_what_the_fifo_accepted_that_repeats_a_restored_key_and_ids_start_above_the_watermark`

---

### UC-FIF-053

**Caso:** As mensagens FIFO restauradas
**Então:** chegam ao primário do grupo pelo caminho da restauração e ficam sem entrega até a liberação; mantêm a chave antes de qualquer provisória.
**Nível:** C
**Testes:**
  - `src/engine/messages/tests/hold.rs::the_release_lists_as_duplicates_what_repeats_a_restored_key_or_an_earlier_publication`
  - `tests/restore_vote.rs::the_release_discards_what_the_fifo_accepted_that_repeats_a_restored_key_and_ids_start_above_the_watermark`

---

### UC-FIF-047

**Caso:** O `receiptToken` de uma mensagem FIFO leva a posição do grupo (`{posição}-{guid}`)  
**Então:** o ack e a alteração da invisibilidade, de qualquer nó, acham o bloco sem saber o grupo; recibo malformado é `409` `message.stale-receipt`.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`

---

### UC-FIF-046

**Caso:** Num nó só (perfil de um nó, fator 1) a FIFO funciona igual  
**Então:** o nó é o primário de todos os grupos (sem repasse), o quórum vale 1 e `replication.factor` 1 é aceito; num reinício, a chave de uma mensagem viva e a de uma confirmada dentro da janela continuam deduplicando (a restauração leva as linhas curtas, PRB-067).  
**Nível:** I  
**Testes:**
  - `tests/fifo.rs::fifo_is_immutable_works_with_auto_create_on_a_single_node`
  - `tests/fifo.rs::a_restart_keeps_the_busy_groups_and_the_rows_that_deduplicate`

---


### UC-FIF-054

**Caso:** Publicar em lote numa fila FIFO: dois grupos, um item repetido e um item sem `groupId`  
**Então:** os itens de um grupo são publicados na ordem da lista (os ids crescem e o grupo os entrega nessa ordem); o repetido responde `200` com `duplicate: true` e o `id` do primeiro; o sem grupo é `400 validation.group-id-required` sozinho  
**Nível:** I  
**Testes:**
  - `tests/messages_batch.rs::on_a_fifo_queue_a_batch_keeps_the_order_of_each_group_and_deduplicates`

---

### UC-FIF-055

**Caso:** Uma fila FIFO com mais chaves de deduplicação na janela que `fifo.dedup.index.max-entries` (padrão 1.000.000 por tópico)  
**Então:** a memória para no teto e a chave que ficou de fora continua deduplicando, achada nas mensagens do tópico em memória ou no banco (a linha curta de uma confirmada) até a janela dela passar; nenhuma publicação é recusada (D89)  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests.rs::above_the_ceiling_the_deduplication_keys_are_looked_up_in_the_topic_and_none_is_lost`
  - `src/config/tests.rs::the_groups_and_the_deduplication_keys_have_a_ceiling_by_default`

---


## GRP: Grupos de mensagens e entrega justa

### UC-GRP-001

**Caso:** O `groupId` é opcional; a mensagem sem grupo pertence a um grupo vazio. Um tópico em que ninguém usa `groupId` tem um grupo só e se comporta como a lista de prontos simples.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/index/tests.rs::messages_without_a_group_are_one_group_of_the_empty_name`

---

### UC-GRP-002

**Caso:** O `groupId` é imutável, guardado com a mensagem (memória ou coluna `group_id`) e devolvido no `GET`; na dead-letter a mensagem mantém o grupo.  
**Nível:** I  
**Testes:**
  - `tests/messages.rs::a_noisy_producer_does_not_delay_a_small_one_over_http`

---

### UC-GRP-003

**Caso:** Numa fila comum o grupo **não** ordena nem serializa a entrega  
**Então:** duas mensagens do mesmo grupo podem estar em voo ao mesmo tempo.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::a_small_group_is_delivered_before_the_big_one_is_exhausted`
  - `tests/messages.rs::a_noisy_producer_does_not_delay_a_small_one_over_http`

---

### UC-GRP-004

**Caso:** Cada dono mantém por grupo os contadores de **prontas** e **em processamento**. Publicação  
**Então:** +1 pronta. Entrega: pronta vira em processamento. Vencimento da invisibilidade (e `PUT` com `0`): volta a pronta. Ack, expiração por `ttl` e dead-letter descontam.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::the_counters_follow_publish_delivery_expiry_ack_and_dead_letter`

---

### UC-GRP-005

**Caso:** `tamanho = em processamento + peso × prontas` com o peso de `delivery.fair.ready-weight` (padrão 0,1). Com peso `0` só conta o que está em processamento; com `1` conta o backlog inteiro.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::the_group_size_weighs_ready_messages_by_the_configured_weight`

---

### UC-GRP-006

**Caso:** A faixa é `⌊log2(tamanho)⌋`, e tamanho menor que 1 conta como 1  
**Então:** tamanho 1 é a faixa 0, 2 e 3 a faixa 1, 4 a 7 a faixa 2.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::the_band_is_the_floor_of_log2_with_a_minimum_size_of_one`

---

### UC-GRP-007

**Caso:** A reposição da lista de prontos percorre os grupos do menor para o maior e toma **uma** mensagem de cada grupo por rodada, até encher a lista.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::the_small_group_is_served_before_the_big_one_is_exhausted`

---

### UC-GRP-008

**Caso:** A lista fica ordenada pela faixa e, dentro dela, pela sanfona. Uma mensagem nova entra na posição da faixa do seu grupo, à frente das de grupos maiores.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::the_small_group_is_served_before_the_big_one_is_exhausted`

---

### UC-GRP-009

**Caso:** Ao tirar um ID, o `GET` confere a faixa atual do grupo  
**Então:** se mudou desde que o ID entrou na lista, o ID é reposicionado e o próximo é considerado.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::the_band_is_checked_again_at_every_pick`

---

### UC-GRP-010

**Caso:** Efeito observável  
**Então:** um grupo com 10 mil mensagens e outro com 5 mensagens publicados juntos: as 5 do grupo pequeno são entregues antes de o grande ser esgotado.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/index/tests.rs::the_small_group_is_served_before_the_big_one_is_exhausted`
  - `src/engine/messages/tests.rs::a_small_group_is_delivered_before_the_big_one_is_exhausted`
  - `tests/messages.rs::a_noisy_producer_does_not_delay_a_small_one_over_http`

---

### UC-GRP-011

**Caso:** Progresso garantido  
**Então:** a cada `delivery.fair.normal-every` entregas (padrão 10), uma pega a mensagem mais antiga da lista, de qualquer grupo; o grupo grande nunca espera sem limite. Com `0`, a garantia é desligada.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/index/tests.rs::every_nth_delivery_takes_the_oldest_of_any_group`
  - `src/engine/messages/index/tests.rs::with_normal_every_zero_the_guarantee_is_off`
  - `src/engine/messages/tests.rs::every_nth_delivery_takes_the_oldest_message_so_the_big_group_never_starves`

---

### UC-GRP-012

**Caso:** Acima de `delivery.fair.max-groups`, os grupos novos compartilham um contador único (tratados como um grupo só), que aparece em `GroupStats` com `overflow: true` e sem `groupId`.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::groups_above_the_ceiling_share_one_counter`
  - `tests/topic_stats.rs::the_shared_counter_shows_as_overflow_and_an_empty_group_disappears`
  - `tests/fifo.rs::a_restart_keeps_the_busy_groups_and_the_rows_that_deduplicate`
  - `src/config/tests.rs::the_groups_and_the_deduplication_keys_have_a_ceiling_by_default`

---

### UC-GRP-013

**Caso:** As contagens por grupo são derivadas  
**Então:** refeitas dos metadados e da coluna `group_id` quando o nó assume blocos ou reinicia.  
**Nível:** C  
**Testes:**

---

### UC-GRP-014

**Caso:** Num distribuidor, o `groupId` é repassado a todas as cópias.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/distributor.rs::the_group_and_the_deduplication_key_go_to_every_copy`

---

### UC-GRP-015

**Caso:** `GET /metrics/topics/{topic}/groups` devolve mensagens, parcela, idade e taxas por `groupId`; `top=N` devolve os `N` maiores sem paginação; `groupId=` devolve só esse; um grupo sem mensagens e sem atividade some.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::group_snapshots_show_counts_bands_and_the_oldest_of_each_group`
  - `tests/topic_stats.rs::the_groups_route_lists_pages_filters_and_tops_the_groups`
  - `tests/topic_stats.rs::the_shared_counter_shows_as_overflow_and_an_empty_group_disappears`

---

### UC-GRP-016

**Caso:** A condição `noisy-group` dispara quando há dois ou mais grupos e o maior ocupa mais de `stats.topics.noisy-group-share` do `depth`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/stats/tests.rs::noisy_group_needs_two_groups_and_more_than_the_share`
  - `tests/topic_stats.rs::noisy_group_fires_with_two_groups_and_the_largest_over_the_share`

---

### UC-GRP-017

**Caso:** A métrica `taba.delivery.fair.wait` mede a espera por faixa  
**Então:** as faixas baixas esperam menos que as altas.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/stats/tests.rs::the_wait_is_kept_per_band_and_the_last_band_is_15_or_more`
  - `tests/metrics.rs::the_wait_is_measured_per_band_and_small_groups_wait_less`

---


## AUT: Autenticação e tokens de acesso

### UC-AUT-001

**Caso:** Sem token raiz (sem `root-token` na pasta de segredos, sem `auth.root-token-file` e sem `auth.root-token`), nenhuma rota de cliente exige nada.  
**Nível:** I  
**Testes:**
  - `src/http/auth/tests.rs::without_a_root_token_nothing_matches`
  - `tests/auth.rs::without_a_root_token_nothing_is_required_and_tokens_are_404`

---

### UC-AUT-002

**Caso:** Com um token raiz (pela pasta de segredos, pelo arquivo ou por `auth.root-token`), a autenticação **liga sozinha** e as rotas de cliente exigem `Authorization: Bearer`.  
**Nível:** I  
**Testes:**
  - `src/http/auth/tests.rs::an_inline_root_token_matches_only_itself`
  - `tests/auth.rs::with_a_root_token_every_client_route_asks_for_a_valid_one_and_the_401_never_says_why`
  - `tests/secrets.rs::a_node_mounting_the_folder_from_init_turns_authentication_on_by_itself`

---

### UC-AUT-003

**Caso:** `auth.enabled=false` força a autenticação desligada, mesmo com a pasta montada.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::auth_disabled_overrides_the_root_token`

---

### UC-AUT-004

**Caso:** `auth.enabled=true` sem token raiz impede o nó de subir; um `auth.root-token-file` definido que não existe também.  
**Nível:** I  
**Testes:**
  - `src/config/tests.rs::forcing_auth_without_a_root_token_stops_startup`
  - `src/config/tests.rs::a_named_root_token_file_that_does_not_exist_stops_startup`

---

### UC-AUT-005

**Caso:** Token raiz com menos de 32 caracteres  
**Então:** o nó não sobe.  
**Nível:** I  
**Testes:**
  - `src/secrets/tests.rs::init_creates_the_certificate_in_tls_and_a_root_token_of_at_least_32_characters`
  - `src/secrets/tests.rs::generated_root_tokens_are_random_and_long_enough`

---

### UC-AUT-006

**Caso:** O `auth.root-token-file` aceita duas linhas (a atual e a anterior) e é relido a cada `auth.reload-interval`  
**Então:** trocar o segredo não reinicia o nó, os dois valem durante a troca, e os tokens já criados seguem valendo.  
**Nível:** I  
**Testes:**
  - `src/http/auth/tests.rs::the_root_token_file_takes_two_lines_and_is_reloaded`
  - `src/http/auth/tests.rs::a_failed_reload_keeps_the_previous_secret`
  - `tests/auth.rs::the_root_token_file_is_reloaded_without_restarting`

---

### UC-AUT-007

**Caso:** Sem token raiz e sem `auth.dev-token` a autenticação não é exigida.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::without_a_root_token_nothing_is_required_and_tokens_are_404`

---

### UC-AUT-008

**Caso:** Sem token, mal formado, desconhecido, revogado ou vencido  
**Então:** `401` `auth.unauthorized` com `WWW-Authenticate: Bearer`; a resposta é igual nos cinco casos (não diz qual).  
**Nível:** U, I  
**Testes:**
  - `src/core/token/tests.rs::malformed_tokens_do_not_parse`
  - `src/engine/tokens/tests.rs::every_invalid_token_is_just_none`
  - `src/engine/tokens/tests.rs::an_expired_token_is_refused_and_the_sweep_erases_it`
  - `tests/auth.rs::with_a_root_token_every_client_route_asks_for_a_valid_one_and_the_401_never_says_why`

---

### UC-AUT-009

**Caso:** `publish` permite só `POST /topics/{topic}/messages`; `consume` permite `GET`, `PUT .../visibility` e `DELETE` de mensagens; `create` permite `POST /topics` e o `autoCreate` (junto de `consume`); `manage` permite `PATCH` e `DELETE` em `/topics/{topic}` **e inclui `create`**; `admin` (os tokens e o cluster) inclui `manage` e `create`. Cada rota fora da permissão  
**Então:** `403` `auth.forbidden`.  
**Nível:** U, I  
**Testes:**
  - `src/core/token/tests.rs::manage_includes_create_and_admin_includes_manage_and_nothing_else_does`
  - `src/http/auth/tests.rs::each_route_asks_for_its_own_permission`
  - `tests/auth.rs::permissions_gate_each_route`

---

### UC-AUT-010

**Caso:** `create` só **cria**  
**Então:** alterar e remover tópicos exige `manage` (ou `admin`, que o inclui).  
**Nível:** I  
**Testes:**
  - `src/http/auth/tests.rs::each_route_asks_for_its_own_permission`
  - `tests/auth.rs::permissions_gate_each_route`

---

### UC-AUT-011

**Caso:** Todo token válido consulta `GET /topics` e `GET /topics/{topic}` dentro dos seus prefixos.  
**Nível:** I  
**Testes:**
  - `src/http/auth/tests.rs::each_route_asks_for_its_own_permission`
  - `tests/auth.rs::permissions_gate_each_route`

---

### UC-AUT-012

**Caso:** Prefixos de tópico  
**Então:** o token só alcança tópicos cujo nome **começa com** algum prefixo; um tópico fora: `403` `auth.out-of-scope`. Sem prefixos, alcança todos.  
**Nível:** U, I  
**Testes:**
  - `src/core/token/tests.rs::prefixes_limit_the_topics_a_token_reaches`
  - `tests/auth.rs::prefixes_confine_a_token_to_its_topics_including_the_dead_letter`
  - `tests/volatile.rs::auto_create_stays_inside_the_token_prefixes`

---

### UC-AUT-013

**Caso:** `GET /topics` com token de prefixos devolve só os tópicos dentro deles.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::prefixes_confine_a_token_to_its_topics_including_the_dead_letter`

---

### UC-AUT-014

**Caso:** `POST /topics` com `create` só aceita nome dentro dos prefixos; num distribuidor, também cada um dos seus `prefixes` de distribuição (senão o token injetaria mensagens em filas fora do alcance). O `PATCH` de `prefixes` segue a mesma regra.  
**Nível:** I  
**Testes:**
  - `src/http/auth/tests.rs::a_distribution_prefix_must_sit_inside_the_token_prefixes`
  - `tests/auth.rs::a_token_only_creates_inside_its_prefixes_including_the_distribution_prefixes`

---

### UC-AUT-015

**Caso:** A dead-letter é alcançada pelo mesmo prefixo da fila de origem.  
**Nível:** I  
**Testes:**
  - `src/core/token/tests.rs::prefixes_limit_the_topics_a_token_reaches`
  - `tests/auth.rs::prefixes_confine_a_token_to_its_topics_including_the_dead_letter`

---

### UC-AUT-016

**Caso:** Num distribuidor, a permissão é conferida só nele; as cópias nas filas destino não são conferidas de novo.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::publishing_to_a_distributor_checks_only_the_distributor`

---

### UC-AUT-017

**Caso:** O token raiz tem acesso total (todas as permissões, sem prefixos) e é o único que usa `/tokens`; nos logs e traces aparece como `token.id=root`.  
**Nível:** I  
**Testes:**
  - `src/http/auth/tests.rs::root_and_open_reach_everything_and_a_token_only_what_it_has`
  - `tests/auth.rs::creating_a_token_returns_the_secret_once_and_reading_never_does`
  - `tests/auth.rs::only_the_root_and_admin_tokens_manage_tokens`

---

### UC-AUT-018

**Caso:** Token com `expiresAt` vencido é recusado com `401`; cada nó o ignora e o apaga na varredura local (`retention.sweep.interval`), sem propagar.  
**Nível:** C  
**Testes:**
  - `src/core/token/tests.rs::a_token_expires_at_the_given_instant`
  - `src/engine/tokens/tests.rs::an_expired_token_is_refused_and_the_sweep_erases_it`
  - `tests/auth.rs::an_expired_token_is_a_401`

---

### UC-AUT-020

**Caso:** O formato do token é `tb_<id>.<segredo>`, com `id` GUID v7 e segredo de 256 bits aleatórios; o cluster guarda só o hash salgado do segredo (`SHA-256(sal ‖ segredo)`, sal aleatório por token).  
**Nível:** U  
**Testes:**
  - `src/core/token/tests.rs::the_token_is_tb_id_dot_a_256_bit_secret`
  - `src/core/token/tests.rs::only_a_salted_hash_is_kept_and_it_verifies_the_secret`
  - `src/core/token/tests.rs::every_token_has_its_own_salt_so_equal_secrets_hash_differently`
  - `src/engine/tokens/tests.rs::creating_returns_the_full_token_once_and_it_authenticates`

---

### UC-AUT-021

**Caso:** O token completo e o segredo nunca vão para logs nem traces; só o `id` (`token.id`). O `id` do token nunca é atributo de métrica.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::creating_a_token_returns_the_secret_once_and_reading_never_does`
  - `tests/metrics.rs::auth_requests_are_counted_by_outcome_and_the_token_id_is_never_a_label`

---

### UC-AUT-022

**Caso:** `POST /tokens` com o token raiz  
**Então:** `201` `TokenCreated`, com `Location: /tokens/{id}` e o campo `token` (o segredo completo), que aparece **só aqui**.  
**Nível:** I  
**Testes:**
  - `src/engine/tokens/tests.rs::creating_returns_the_full_token_once_and_it_authenticates`
  - `tests/auth.rs::creating_a_token_returns_the_secret_once_and_reading_never_does`

---

### UC-AUT-023

**Caso:** `POST /tokens` inválido (`permissions` vazia ou desconhecida, `name` fora do padrão, prefixo inválido ou acima de 20, `expiresAt` no passado)  
**Então:** `400`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/tokens/tests.rs::invalid_requests_are_400_with_the_field`
  - `tests/auth.rs::an_invalid_token_request_is_400`

---

### UC-AUT-024

**Caso:** `/tokens` com um token que não é o raiz  
**Então:** `403` `auth.forbidden`. Sem token: `401`.  
**Nível:** I  
**Testes:**
  - `src/http/auth/tests.rs::each_route_asks_for_its_own_permission`
  - `tests/auth.rs::only_the_root_and_admin_tokens_manage_tokens`

---

### UC-AUT-025

**Caso:** `/tokens` com a autenticação desligada  
**Então:** `404` `route.not-found`.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::without_a_root_token_nothing_is_required_and_tokens_are_404`

---

### UC-AUT-026

**Caso:** `GET /tokens` é paginada, nunca devolve o segredo, aceita `sort` por `id` e `createdAt` (não `name`, que é alterável  
**Então:** `400`) e o filtro `name` por trecho.  
**Nível:** I  
**Testes:**
  - `src/engine/tokens/tests.rs::listing_is_paginated_by_id_or_creation_and_filters_by_name`
  - `tests/auth.rs::creating_a_token_returns_the_secret_once_and_reading_never_does`
  - `tests/auth.rs::listing_tokens_is_paginated_filtered_and_refuses_sorting_by_name`

---

### UC-AUT-027

**Caso:** `GET /tokens/{id}`  
**Então:** `200` `Token`, ou `404` `token.not-found`.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::creating_a_token_returns_the_secret_once_and_reading_never_does`
  - `tests/auth.rs::patching_and_revoking_tokens`

---

### UC-AUT-028

**Caso:** `PATCH /tokens/{id}` altera só `name` e `expiresAt` (`null` remove o prazo); permissões e prefixos são imutáveis (`400` `validation.immutable-field`).  
**Nível:** I  
**Testes:**
  - `src/engine/tokens/tests.rs::patch_changes_only_the_name_and_the_expiry`
  - `tests/auth.rs::patching_and_revoking_tokens`

---

### UC-AUT-029

**Caso:** `DELETE /tokens/{id}`  
**Então:** `204`; as chamadas seguintes com o token respondem `401`, em **todos** os nós, a partir do commit; um segundo `DELETE`: `404`.  
**Nível:** I, C  
**Testes:**
  - `src/engine/tokens/tests.rs::revoking_makes_the_token_unknown_and_a_second_revoke_is_404`
  - `tests/auth.rs::patching_and_revoking_tokens`

---

### UC-AUT-032

**Caso:** Cada token é uma linha da tabela `tokens` do `_node.db`, gravada no commit em cada nó, com o sal e o hash do segredo (nunca o segredo).  
**Nível:** I, C  
**Testes:**
  - `src/engine/tokens/tests.rs::a_failed_write_leaves_no_visible_token`
  - `src/engine/tokens/tests.rs::the_store_keeps_the_tokens_that_were_created`
  - `src/storage/tokens/tests.rs::tokens_are_rows_of_the_node_db_with_the_hash_and_the_salt`
  - `src/storage/tokens/tests.rs::the_secret_is_never_in_the_database_file`

---

### UC-AUT-035

**Caso:** As rotas de operação (na porta de operação) e as do cluster não usam o token de acesso.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::the_operations_routes_do_not_use_the_access_token`

---

### UC-AUT-036

**Caso:** Eventos  
**Então:** token criado, alterado e revogado (`info`, com o `id`); chamada recusada por `401`/`403` (`warn`, amostrada em volume). `taba.auth.requests` conta por `outcome` (`ok`, `unauthorized`, `forbidden`) e `taba.auth.tokens` traz quantos o nó conhece.  
**Nível:** I  
**Testes:**
  - `tests/metrics.rs::auth_requests_are_counted_by_outcome_and_the_token_id_is_never_a_label`
  - `tests/metrics.rs::without_authentication_there_are_no_auth_series`

---

### UC-AUT-037

**Caso:** Um token válido chama uma rota para a qual não tem permissão  
**Então:** O `403 auth.forbidden` traz `required`: `root` nas rotas só do raiz, o nome da permissão (`manage`, `admin`...) nas demais; os outros erros não têm esse campo.  
**Nível:** U, I  
**Testes:**
  - `src/core/error/tests.rs::a_forbidden_error_says_what_was_missing_and_other_errors_leave_the_field_out`
  - `tests/nodes_api.rs::a_forbidden_answer_says_what_the_token_lacked`

---

### UC-AUT-038

**Caso:** `GET /auth/me`  
**Então:** Qualquer token válido recebe seu `id`, `name`, `permissions`, `topicPrefixes`, `expiresAt` e `root: false`; o token raiz recebe `root: true` e todas as permissões; sem token, `401`.  
**Nível:** I  
**Testes:**
  - `tests/nodes_api.rs::auth_me_says_who_the_token_is_and_what_it_can_do`

---

### UC-AUT-039

**Caso:** O que um token que não é o raiz pode ver: `GET /nodes`, `GET /stats/topics`, `/stats/topics/{topic}` e `/groups`  
**Então:** `GET /nodes` lista os nós sem endereços; a lista de estatísticas só traz os tópicos dentro dos prefixos do token e `/stats/topics/{topic}` fora deles é `403 auth.out-of-scope`; as rotas de cluster e de nó pedem o token raiz.  
**Nível:** U, I  
**Testes:**
  - `src/http/auth/tests.rs::the_monitoring_routes_split_between_any_token_and_the_root_token`
  - `tests/nodes_api.rs::any_valid_token_lists_the_nodes_and_sees_the_statistics_of_its_prefixes`

---


### UC-AUT-040

**Caso:** Na porta do cliente as sondas são abertas e `/metrics` aceita qualquer token válido  
**Então:** `GET /health/live` e `GET /health/ready` respondem sem token; `GET /metrics` responde `401` sem token ou com token inválido e `200` com qualquer token válido (sem permissão específica); o resto das rotas de operação não existe ali (`404`). Na porta de operação `/metrics` não pede token.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::on_the_client_port_the_probes_are_open_and_the_metrics_take_any_valid_token`
  - `tests/auth.rs::a_node_in_drain_still_shows_its_metrics_to_any_valid_token`

---

### UC-AUT-041

**Caso:** Toda rota do documento de cliente tem sua exigência decidida na tabela de autorização
**Então:** uma rota é casada pelo gabarito com que foi registrada, e os documentos a registram com o gabarito que mostram; toda rota documentada, exceto as sondas (abertas de propósito), tem uma entrada em `need()`, então renomear um parâmetro de caminho não pode fazer uma rota escapar da sua permissão.
**Nível:** U
**Testes:**
  - `src/http/auth/tests.rs::every_route_of_the_client_document_has_its_requirement_decided`

---

## LIM: Rate limit e IP do cliente

### UC-LIM-001

**Caso:** Excedido o limite de publicação, consumo ou administrativo  
**Então:** `429` `rate-limit.exceeded` com `Retry-After`.  
**Nível:** I  
**Testes:**
  - `src/http/ratelimit/tests.rs::the_retry_after_is_the_wait_for_a_whole_token`
  - `src/http/ratelimit/tests.rs::a_category_without_a_rate_is_unlimited`
  - `tests/ratelimit.rs::exceeding_a_category_gives_429_with_retry_after_and_only_that_category`
  - `tests/ratelimit.rs::admin_and_consume_have_their_own_counters`
  - `tests/ratelimit.rs::without_configured_rates_nothing_is_limited`

---

### UC-LIM-002

**Caso:** As categorias são independentes  
**Então:** publicação (`POST .../messages`), consumo (`GET`, `PUT .../visibility`, `DELETE` de mensagem) e administrativo (`/topics`, `/tokens`). Estourar uma não afeta as outras.  
**Nível:** I  
**Testes:**
  - `src/http/ratelimit/tests.rs::categories_and_clients_count_separately`
  - `src/http/ratelimit/tests.rs::routes_are_classified_by_category_and_the_probes_are_exempt`
  - `tests/ratelimit.rs::exceeding_a_category_gives_429_with_retry_after_and_only_that_category`
  - `tests/ratelimit.rs::admin_and_consume_have_their_own_counters`

---

### UC-LIM-003

**Caso:** O limite é taxa mais estouro (`ratelimit.burst`)  
**Então:** picos curtos dentro do burst não são rejeitados.  
**Nível:** U, I  
**Testes:**
  - `src/http/ratelimit/tests.rs::a_burst_is_absorbed_and_then_the_rate_applies`
  - `src/http/ratelimit/tests.rs::without_a_burst_the_capacity_is_one_second_of_the_rate`
  - `src/http/ratelimit/tests.rs::tokens_never_pile_up_past_the_burst`
  - `tests/ratelimit.rs::exceeding_a_category_gives_429_with_retry_after_and_only_that_category`

---

### UC-LIM-004

**Caso:** Com token válido (inclusive o raiz), a chave do contador é o `id` do token em cada categoria, mesmo mudando de IP; um `403` também conta no token.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::the_rate_limit_counts_by_token_when_valid_and_by_ip_otherwise`

---

### UC-LIM-005

**Caso:** Sem token válido (autenticação desligada, `401`, rotas de operação), a chave é o IP do cliente. Tentar adivinhar tokens não fica sem limite.  
**Nível:** I  
**Testes:**
  - `src/http/ratelimit/tests.rs::idle_counters_are_dropped_when_the_map_grows`
  - `tests/auth.rs::the_rate_limit_counts_by_token_when_valid_and_by_ip_otherwise`
  - `tests/ratelimit.rs::without_a_token_the_counter_is_per_client_ip_from_the_headers`

---

### UC-LIM-006

**Caso:** A autenticação vem antes do rate limit, e um token só vira chave **depois de validado** (ninguém esgota o limite de outro citando o `id` dele).  
**Nível:** U, I  
**Testes:**
  - `tests/auth.rs::the_rate_limit_counts_by_token_when_valid_and_by_ip_otherwise`

---

### UC-LIM-007

**Caso:** Todos os tokens têm o mesmo limite; não há limite próprio por token.  
**Nível:** I  
**Testes:**
  - `tests/auth.rs::the_rate_limit_counts_by_token_when_valid_and_by_ip_otherwise`

---

### UC-LIM-009

**Caso:** `/health/live`, `/health/ready`, `/metrics` e `/health/cluster?scope=node` nunca respondem `429`.  
**Nível:** I  
**Testes:**
  - `src/http/ratelimit/tests.rs::routes_are_classified_by_category_and_the_probes_are_exempt`
  - `tests/ratelimit.rs::probes_are_exempt_and_the_cluster_query_has_its_own_category`

---

### UC-LIM-010

**Caso:** `/health/cluster?scope=cluster` e `/metrics/topics` têm categoria própria (`ratelimit.ops.rps`, por IP, com o mesmo burst).  
**Nível:** I  
**Testes:**
  - `src/http/ratelimit/tests.rs::routes_are_classified_by_category_and_the_probes_are_exempt`
  - `tests/ratelimit.rs::probes_are_exempt_and_the_cluster_query_has_its_own_category`

---

### UC-LIM-011

**Caso:** O IP do cliente vem do primeiro endereço do primeiro cabeçalho presente de `client-ip.headers` (padrão `X-Forwarded-For`), só se a conexão vier de `client-ip.trusted-proxies` (vazia  
**Então:** aceita de qualquer origem). Cabeçalho ausente ou inválido: vale o endereço da conexão.  
**Nível:** U, I  
**Testes:**
  - `src/http/client_ip/tests.rs::the_first_address_of_the_first_present_header_wins`
  - `src/http/client_ip/tests.rs::a_missing_or_invalid_header_falls_back_to_the_connection`
  - `src/http/client_ip/tests.rs::addresses_with_a_port_and_ipv6_are_understood`
  - `src/http/client_ip/tests.rs::headers_are_only_trusted_from_the_trusted_proxies`
  - `tests/ratelimit.rs::without_a_token_the_counter_is_per_client_ip_from_the_headers`
  - `tests/ratelimit.rs::the_headers_only_count_from_the_trusted_proxies`

---

### UC-LIM-012

**Caso:** Com `client-ip.headers.enabled=false` vale sempre o endereço da conexão.  
**Nível:** U, I  
**Testes:**
  - `src/http/client_ip/tests.rs::disabled_headers_always_use_the_connection`
  - `tests/ratelimit.rs::with_the_headers_disabled_a_forged_one_does_not_escape_the_limit`
  - `tests/ratelimit.rs::the_allowed_ips_trust_a_forwarded_ip_only_from_a_trusted_proxy`

---

### UC-LIM-013

**Caso:** O `operations.allowed-ips` confere o endereço da conexão; o IP de um cabeçalho só vale se a conexão vem de um proxy de `client-ip.trusted-proxies`, nunca com a lista vazia (PRB-015).  
**Nível:** I  
**Testes:**

---

### UC-LIM-015

**Caso:** `taba.ratelimit.rejected` conta as rejeições por `category` (`publish`, `consume`, `admin`, `ops`) e `key` (`token` ou `ip`).  
**Nível:** I  
**Testes:**
  - `tests/metrics.rs::rate_limit_rejections_are_counted_by_category_and_key_and_metrics_is_exempt`

---


## PAG: Paginação

### UC-PAG-001

**Caso:** A resposta é `Page<T>`  
**Então:** `items` e, havendo mais, `nextCursor`; **na última página `nextCursor` não existe**.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::pages_carry_next_cursor_only_when_there_is_more_and_bad_params_are_400`

---

### UC-PAG-002

**Caso:** `limit` fora da faixa  
**Então:** `400` `validation.out-of-range`. `cursor` malformado: `400` `validation.invalid-cursor`.  
**Nível:** U, I  
**Testes:**
  - `src/core/pagination/tests.rs::malformed_cursor_is_invalid_cursor`
  - `src/core/pagination/tests.rs::limit_must_be_between_one_and_the_maximum`
  - `src/engine/topics/tests.rs::a_cursor_only_works_with_the_sort_and_filter_that_made_it`
  - `tests/topics.rs::pages_carry_next_cursor_only_when_there_is_more_and_bad_params_are_400`

---

### UC-PAG-003

**Caso:** Percorrer todas as páginas devolve cada item que existia durante o percurso inteiro, **sem repetir**.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::walking_the_pages_returns_everything_once_and_cursors_are_stable_and_bound_to_the_query`

---

### UC-PAG-005

**Caso:** Cursor usado com `sort` ou filtros diferentes dos que o geraram  
**Então:** `400` `validation.invalid-cursor`.  
**Nível:** U, I  
**Testes:**
  - `src/engine/topics/tests.rs::a_cursor_only_works_with_the_sort_and_filter_that_made_it`
  - `tests/topics.rs::walking_the_pages_returns_everything_once_and_cursors_are_stable_and_bound_to_the_query`

---

### UC-PAG-006

**Caso:** Repetir um cursor devolve a mesma página enquanto os dados não mudarem, e o cursor não expira.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::walking_the_pages_returns_everything_once_and_cursors_are_stable_and_bound_to_the_query`

---

### UC-PAG-007

**Caso:** A ordem é total e estável  
**Então:** toda ordenação termina num campo único e imutável (nome ou `id`); `sort=-createdAt` vale `(createdAt desc, id asc)`; itens com o mesmo `createdAt` não se perdem entre páginas.  
**Nível:** U, I  
**Testes:**
  - `src/engine/topics/tests.rs::walking_every_page_returns_each_item_once_even_with_equal_creation_times`

---

### UC-PAG-008

**Caso:** Não há `page`, `offset` nem `total`.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::pages_carry_next_cursor_only_when_there_is_more_and_bad_params_are_400`

---

### UC-PAG-009

**Caso:** `GET /metrics/topics` não aceita `sort` (`400`) e pagina sempre por nome.  
**Nível:** I  
**Testes:**
  - `tests/topic_stats.rs::pages_by_name_and_validates_the_parameters`

---

## CNV: Convenções comuns da API (formato, cabeçalhos, erros, status)

### UC-CNV-001

**Caso:** JSON em UTF-8, campos em `camelCase`, enumerações em minúsculas com hífen, datas RFC 3339 em UTC com milissegundos (`2026-10-06T12:00:00.000Z`), durações em segundos inteiros, tamanhos em bytes, identificadores GUID v7 em minúsculas.  
**Nível:** U, I  
**Testes:**
  - `src/core/id/tests.rs::generated_ids_are_lowercase_canonical_v7`
  - `src/core/time/tests.rs::formats_as_rfc3339_utc_with_milliseconds`

---

### UC-CNV-002

**Caso:** Campo ausente = não se aplica ao recurso; campo `null` = aplica-se e está sem valor próprio (`ttl: null` usa o padrão).  
**Nível:** I  
**Testes:**
  - `src/core/topic/tests.rs::queue_json_has_null_for_defaults_and_distributor_json_omits_queue_fields`

---

### UC-CNV-003

**Caso:** Requisição com corpo JSON e `Content-Type` diferente de `application/json`  
**Então:** `415` `media.unsupported`. A exceção é a publicação de mensagem, que aceita qualquer media type.  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::a_json_route_with_another_content_type_is_415`

---

### UC-CNV-004

**Caso:** `X-Request-Id` de 1 a 128 caracteres de `A-Za-z0-9_-.:`  
**Então:** devolvido igual na resposta. Sem ele, o nó gera um GUID v7. Está **sempre** na resposta e igual ao `requestId` do corpo de erro.  
**Nível:** I  
**Testes:**
  - `src/http/common/tests.rs::client_request_id_is_echoed_in_header_and_error_body`
  - `src/http/common/tests.rs::missing_or_invalid_request_id_is_replaced_by_a_guid_v7`
  - `src/http/common/tests.rs::unknown_route_is_a_404_error_response_with_matching_request_id`
  - `tests/listeners.rs::every_response_carries_the_request_id`

---

### UC-CNV-006

**Caso:** Toda resposta de erro (`4xx` e `5xx`) de rota JSON é `ErrorResponse`  
**Então:** `code` (formato `grupo.motivo`), `message`, `requestId` e, quando há mais de um problema, `details` (`field`, `code`, `message`). O status vai só na linha de status.  
**Nível:** U, I  
**Testes:**
  - `src/core/error/tests.rs::codes_follow_group_dot_reason`
  - `src/core/error/tests.rs::error_response_has_no_status_nor_retry_after`
  - `src/core/error/tests.rs::details_carry_field_code_and_message`
  - `src/http/common/tests.rs::unknown_route_is_a_404_error_response_with_matching_request_id`

---

### UC-CNV-007

**Caso:** `Retry-After` só no cabeçalho (nunca no corpo), em `429`, `503` e `403` por freezing; `WWW-Authenticate: Bearer` no `401`; `Location` no `201`.  
**Nível:** I  
**Testes:**
  - `src/http/common/tests.rs::retry_after_goes_only_in_the_header_and_401_asks_for_a_bearer_token`

---

### UC-CNV-008

**Caso:** Cada `code` do catálogo tem um status HTTP fixo; o catálogo inteiro é conferido por teste de tabela (código → status).  
**Nível:** U  
**Testes:**
  - `src/core/error/tests.rs::every_code_has_the_documented_status`

---

### UC-CNV-009

**Caso:** Campo desconhecido na requisição  
**Então:** `400` `validation.unknown-field`. Campo obrigatório ausente: `400` `validation.required`, com o campo em `details`.  
**Nível:** U, I  
**Testes:**
  - `tests/topics.rs::unknown_and_missing_fields_are_400_naming_the_field`

---

### UC-CNV-010

**Caso:** `POST`, `PATCH` e `DELETE` que não esperam corpo ignoram o que vier; `204` nunca tem corpo.  
**Nível:** I  
**Testes:**
  - `tests/operations.rs::a_post_that_expects_no_body_ignores_the_one_it_gets`
  - `tests/topics.rs::a_delete_ignores_the_body_it_gets_and_the_204_has_none`

---

### UC-CNV-011

**Caso:** A porta de cliente responde `404` `route.not-found` a `/cluster/*`; a porta do cluster responde `404` a tudo que não seja `/cluster/*`.  
**Nível:** I, C  
**Testes:**
  - `tests/listeners.rs::client_port_hides_cluster_routes_and_cluster_port_serves_only_cluster_routes`

---

### UC-CNV-012

**Caso:** Falha inesperada do nó  
**Então:** `500` `internal.error` com `ErrorResponse`.  
**Nível:** U, I  
**Testes:**
  - `src/http/common/tests.rs::a_panic_in_a_handler_becomes_500_internal_error`

---


### UC-CNV-014

**Caso:** Erro dentro de um resultado parcial (`200` do distribuidor) leva `error` com `code` e `message`, **sem status**  
**Então:** o status do item é o do `code` no catálogo.  
**Nível:** I  
**Testes:**
  - `tests/messages.rs::a_distributor_copies_to_matching_queues_and_reports_each_one`

---

### UC-CNV-016

**Caso:** `Accept: application/openmetrics-text` no `/metrics` pede OpenMetrics; o padrão é o texto do Prometheus.  
**Nível:** I  
**Testes:**
  - `tests/metrics.rs::metrics_is_the_prometheus_text_of_this_node_only`

---

### UC-CNV-017

**Caso:** Os DTOs reutilizados `Ack`, `StreamEnd` e `ConditionEntry` têm os campos e tipos definidos em 06d §8.3.7 (`severity` de `ConditionEntry` só vale `info`, `warning` ou `critical`).  
**Nível:** U  
**Testes:**
  - `src/cluster/health/tests.rs::a_condition_entry_has_a_name_and_a_severity_of_the_document`
  - `src/cluster/protocol/dto_tests.rs::the_ack_and_the_stream_end_have_the_fields_and_types_of_the_document`
**Observação:** `Severity` hoje só tem `warning` e `critical`: nenhuma condição produz `info`.

---

### UC-CNV-018

**Caso:** Cada porta serve o documento OpenAPI da sua API e uma interface, sem token
**Então:** `GET /openapi/client.json` e `/docs` na `api.port`, `GET /openapi/monitoring.json` e `/docs` na `operations.port`, abertos mesmo com a autenticação ligada; cada porta tem só o seu documento (`404` para o outro); a interface é embutida (nada é carregado da internet); o documento lista só as rotas que o nó tem (sem `/tokens` sem autenticação, sem `/metrics` com o Prometheus desligado) e é o que o `taba openapi` imprime. Toda operação tem `operationId`, uma tag e respostas, toda resposta de erro é um `ErrorResponse` (as sondas, um `HealthResponse`), e as sondas não pedem token onde o resto pede.
**Nível:** I, U
**Testes:**
  - `tests/openapi.rs::each_port_serves_its_own_document_and_an_interface_without_a_token`
  - `tests/openapi.rs::the_document_only_lists_the_routes_the_node_has`
  - `tests/openapi.rs::every_operation_is_identified_described_and_has_its_security_decided`
  - `tests/openapi.rs::the_documentation_of_the_monitoring_port_follows_its_ip_filter`

---

### UC-CNV-019

**Caso:** As respostas que um nó realmente dá são as que os documentos descrevem
**Então:** para cada rota exercitada (tópicos, mensagens com corpos JSON, texto e binário e um distribuidor, tokens, quem é o chamador, os nós, o cluster, as estatísticas, as sondas e as rotas de monitoramento) o status está listado no documento e o corpo JSON bate com o schema documentado para aquele status; a própria verificação recusa um corpo que não bate e um status que não está listado.
**Nível:** I
**Testes:**
  - `tests/openapi.rs::the_answers_of_the_client_api_match_the_document`
  - `tests/openapi.rs::the_answers_of_the_tokens_routes_match_the_document`
  - `tests/openapi.rs::the_answers_of_the_monitoring_port_match_the_document`
  - `tests/openapi.rs::the_check_refuses_a_body_that_does_not_match_its_schema`
  - `tests/openapi.rs::the_check_refuses_a_status_the_document_does_not_list`

---

### UC-CNV-020

**Caso:** Os documentos em `openapi/` são os que o servidor gera
**Então:** `openapi/client.json` e `openapi/monitoring.json` são iguais ao que o `taba openapi` imprime (o `info.version` à parte); senão o teste falha e diz como gerá-los de novo.
**Nível:** I
**Testes:**
  - `tests/openapi.rs::the_published_documents_are_the_ones_the_server_generates`

---

## CNT: Conectores

### UC-CNT-001

**Caso:** O conector oferece as nove operações (`createTopic`, `getTopic`, `listTopics`, `updateTopic`, `deleteTopic`, `publish`, `consume`, `ack`, `changeVisibility`), cada uma montando o verbo, o caminho, a query, os cabeçalhos e o corpo da rota correspondente.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_nine_operations_build_the_expected_routes`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::create_topic_sends_only_what_was_filled`
  - `connectors/rust/client/src/client/tests.rs::topic_operations_build_the_expected_routes`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theNineOperationsBuildTheExpectedRoutes`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::createTopicSendsOnlyWhatWasFilled`
  - `connectors/node/test/client.test.js::the nine operations build the expected routes`
  - `connectors/node/test/client.test.js::create topic sends only what was filled`
  - `connectors/python/tests/test_client.py::test_the_nine_operations_build_the_expected_routes`
  - `connectors/python/tests/test_client.py::test_create_topic_sends_only_what_was_filled`
  - `connectors/go/client_test.go::TestTheNineOperationsBuildTheExpectedRoutes`
  - `connectors/go/client_test.go::TestCreateTopicSendsOnlyWhatWasFilled`
  - `connectors/go/client_test.go::TestATopicReadsEveryFieldTheServerReturns`
  - `connectors/php/tests/ClientTest.php::testTheNineOperationsBuildTheExpectedRoutes`
  - `connectors/php/tests/ClientTest.php::testCreateTopicSendsOnlyWhatWasFilled`
  - `connectors/php/tests/RealHttpTest.php::testTheRequestGoesOnTheWireWithTheRightVerbHeadersAndBody`
  - `connectors/ruby/test/client_test.rb::test_the_nine_operations_build_the_expected_routes`
  - `connectors/ruby/test/client_test.rb::test_create_topic_sends_only_what_was_filled`

---

### UC-CNT-002

**Caso:** `baseUrl` é obrigatório. Os padrões são `connectTimeout` 5 s, `requestTimeout` 30 s, `maxAttempts` 3 e `userAgent` `taba-<linguagem>/<versão>`.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::config_defaults_and_required_base_url`
  - `connectors/rust/client/src/client/tests.rs::config_defaults_and_required_base_url`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::configDefaultsAndRequiredBaseUrl`
  - `connectors/node/test/client.test.js::config defaults and required base url`
  - `connectors/python/tests/test_client.py::test_config_defaults_and_required_base_url`
  - `connectors/go/client_test.go::TestConfigDefaultsAndRequiredBaseURL`
  - `connectors/php/tests/ClientTest.php::testConfigDefaultsAndRequiredBaseUrl`
  - `connectors/php/tests/RealHttpTest.php::testAnInvalidAddressNeverReachesTheNetwork`
  - `connectors/ruby/test/client_test.rb::test_config_defaults_and_required_base_url`

---

### UC-CNT-003

**Caso:** Com `token`, todas as chamadas levam `Authorization: Bearer`; sem ele, nenhuma leva o cabeçalho.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_token_goes_in_every_call_and_without_it_no_call_carries_authorization`
  - `connectors/rust/client/src/client/tests.rs::headers_carry_the_token_the_agent_and_the_optional_ids`
  - `connectors/rust/client/src/client/tests.rs::without_a_token_no_call_carries_authorization`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aTokenGoesInEveryCallAndWithoutItNoCallCarriesAuthorization`
  - `connectors/node/test/client.test.js::a token goes in every call and without it no call carries authorization`
  - `connectors/python/tests/test_client.py::test_a_token_goes_in_every_call_and_without_it_no_call_carries_authorization`
  - `connectors/go/client_test.go::TestATokenGoesInEveryCallAndWithoutItNoCallCarriesAuthorization`
  - `connectors/php/tests/ClientTest.php::testATokenGoesInEveryCallAndWithoutItNoCallCarriesAuthorization`
  - `connectors/php/tests/RealHttpTest.php::testTheRequestGoesOnTheWireWithTheRightVerbHeadersAndBody`
  - `connectors/ruby/test/client_test.rb::test_a_token_goes_in_every_call_and_without_it_no_call_carries_authorization`

---

### UC-CNT-004

**Caso:** `publish` recebe os bytes e o `Content-Type`; `publishRawJson` e `publishText` só escolhem o `Content-Type`; as opções `groupId`, `deduplicationId`, `contentType` e `requestId` viram query e cabeçalhos corretos. O conector não valida o corpo.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_distributor_answer_lists_each_copy_and_the_partial_failures`
  - `connectors/rust/client/src/client/tests.rs::publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::publishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aDistributorAnswerListsEachCopyAndThePartialFailures`
  - `connectors/node/test/client.test.js::publish sends raw bytes with content type and query`
  - `connectors/node/test/client.test.js::a distributor answer lists each copy and the partial failures`
  - `connectors/python/tests/test_client.py::test_publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/python/tests/test_client.py::test_a_distributor_answer_lists_each_copy_and_the_partial_failures`
  - `connectors/go/client_test.go::TestPublishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/go/client_test.go::TestADistributorAnswerListsEachCopyAndThePartialFailures`
  - `connectors/php/tests/ClientTest.php::testPublishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/php/tests/ClientTest.php::testADistributorAnswerListsEachCopyAndThePartialFailures`
  - `connectors/php/tests/RealHttpTest.php::testBinaryBodiesGoOutByteForByte`
  - `connectors/ruby/test/client_test.rb::test_publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/ruby/test/client_test.rb::test_a_distributor_answer_lists_each_copy_and_the_partial_failures`

---

### UC-CNT-005

**Caso:** `consume` envia só os valores que a pessoa informou (`maxMessages`, `visibilityTimeout`, `waitTime`, `autoCreate`, `volatile`, `idleTimeout`, `fifo`, `tags` como `tag.<chave>`) e **não aplica padrões próprios**.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::consume_sends_only_what_was_given`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::auto_create_parameters_are_left_out_without_auto_create`
  - `connectors/rust/client/src/client/tests.rs::consume_sends_only_what_was_given_and_reads_for_wait_time_plus_ten`
  - `connectors/rust/client/src/client/tests.rs::auto_create_parameters_are_left_out_without_auto_create`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::consumeSendsOnlyWhatWasGiven`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::autoCreateParametersAreLeftOutWithoutAutoCreate`
  - `connectors/node/test/client.test.js::consume sends only what was given`
  - `connectors/node/test/client.test.js::auto create parameters are left out without auto create`
  - `connectors/python/tests/test_client.py::test_consume_sends_only_what_was_given`
  - `connectors/python/tests/test_client.py::test_auto_create_parameters_are_left_out_without_auto_create`
  - `connectors/go/client_test.go::TestConsumeSendsOnlyWhatWasGiven`
  - `connectors/go/client_test.go::TestAutoCreateParametersAreLeftOutWithoutAutoCreate`
  - `connectors/php/tests/ClientTest.php::testConsumeSendsOnlyWhatWasGiven`
  - `connectors/php/tests/ClientTest.php::testAutoCreateParametersAreLeftOutWithoutAutoCreate`
  - `connectors/ruby/test/client_test.rb::test_consume_sends_only_what_was_given`
  - `connectors/ruby/test/client_test.rb::test_auto_create_parameters_are_left_out_without_auto_create`

---

### UC-CNT-006

**Caso:** `ack` e `changeVisibility` mandam o `receiptToken` na query.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::ack_and_visibility_put_the_receipt_token_in_the_query`
  - `connectors/rust/client/src/client/tests.rs::ack_and_visibility_put_the_receipt_token_in_the_query`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::ackAndVisibilityPutTheReceiptTokenInTheQuery`
  - `connectors/node/test/client.test.js::ack and visibility put the receipt token in the query`
  - `connectors/python/tests/test_client.py::test_ack_and_visibility_put_the_receipt_token_in_the_query`
  - `connectors/go/client_test.go::TestAckAndVisibilityPutTheReceiptTokenInTheQuery`
  - `connectors/php/tests/ClientTest.php::testAckAndVisibilityPutTheReceiptTokenInTheQuery`
  - `connectors/ruby/test/client_test.rb::test_ack_and_visibility_put_the_receipt_token_in_the_query`

---

### UC-CNT-007

**Caso:** `listTopics` aceita `limit`, `cursor` e `name`, e oferece um iterador sobre todas as páginas onde a linguagem permite.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::list_all_topics_follows_next_cursor_until_the_last_page`
  - `connectors/rust/client/src/client/tests.rs::list_all_topics_follows_next_cursor_until_the_last_page`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::listAllTopicsFollowsNextCursorUntilTheLastPage`
  - `connectors/node/test/client.test.js::list all topics follows next cursor until the last page`
  - `connectors/python/tests/test_client.py::test_list_all_topics_follows_next_cursor_until_the_last_page`
  - `connectors/go/client_test.go::TestListAllTopicsFollowsNextCursorUntilTheLastPage`
  - `connectors/php/tests/ClientTest.php::testListAllTopicsFollowsNextCursorUntilTheLastPage`
  - `connectors/ruby/test/client_test.rb::test_list_all_topics_follows_next_cursor_until_the_last_page`

---

### UC-CNT-008

**Caso:** O tempo limite de leitura do `consume` é `waitTime + 10 s`, nunca o `requestTimeout`  
**Então:** um `waitTime` de 20 s com `requestTimeout` de 30 s não derruba a chamada.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_consume_read_timeout_is_wait_time_plus_ten_seconds_and_not_the_request_timeout`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::long_polling_waits_on_an_empty_queue_and_returns_as_soon_as_a_message_arrives`
  - `connectors/rust/client/src/client/tests.rs::consume_sends_only_what_was_given_and_reads_for_wait_time_plus_ten`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theConsumeReadTimeoutIsWaitTimePlusTenSecondsAndNotTheRequestTimeout`
  - `connectors/node/test/client.test.js::the consume read timeout is wait time plus ten seconds and not the request timeout`
  - `connectors/python/tests/test_client.py::test_the_consume_read_timeout_is_wait_time_plus_ten_seconds_and_not_the_request_timeout`
  - `connectors/go/client_test.go::TestTheConsumeReadTimeoutIsWaitTimePlusTenSecondsAndNotTheRequestTimeout`
  - `connectors/php/tests/ClientTest.php::testTheConsumeReadTimeoutIsWaitTimePlusTenSecondsAndNotTheRequestTimeout`
  - `connectors/ruby/test/client_test.rb::test_the_consume_read_timeout_is_wait_time_plus_ten_seconds_and_not_the_request_timeout`

---

### UC-CNT-009

**Caso:** Estouro de tempo no `consume` **não** é repetido  
**Então:** o conector devolve o erro de tempo (`client.timeout`).  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_timeout_is_not_repeated_and_is_a_client_side_error`
  - `connectors/rust/client/src/client/tests.rs::a_timeout_after_sending_is_not_repeated`
  - `connectors/rust/client/src/transport/tests.rs::a_silent_server_times_out_after_the_request_was_sent`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aTimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/node/test/client.test.js::a timeout is not repeated and is a client side error`
  - `connectors/python/tests/test_client.py::test_a_timeout_is_not_repeated_and_is_a_client_side_error`
  - `connectors/go/client_test.go::TestATimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/php/tests/ClientTest.php::testATimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/php/tests/RealHttpTest.php::testATimeoutOfTheRealTransportIsNotRepeated`
  - `connectors/ruby/test/client_test.rb::test_a_timeout_is_not_repeated_and_is_a_client_side_error`

---

### UC-CNT-010

**Caso:** `429` e `503` são repetidos até `maxAttempts` esperando o `Retry-After`; sem ele, esperam 1 s, 2 s, 4 s.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::retries_429_and_503_waiting_for_retry_after_then_backoff`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::backoff_without_retry_after_is_one_two_four_seconds_up_to_max_attempts`
  - `connectors/rust/client/src/client/tests.rs::retries_429_and_503_waiting_for_retry_after_then_backoff`
  - `connectors/rust/client/src/client/tests.rs::backoff_without_retry_after_is_one_two_four_seconds_up_to_max_attempts`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::retries429And503WaitingForRetryAfterThenBackoff`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::backoffWithoutRetryAfterIsOneTwoFourSecondsUpToMaxAttempts`
  - `connectors/node/test/client.test.js::retries 429 and 503 waiting for retry after then backoff`
  - `connectors/node/test/client.test.js::backoff without retry after is one two four seconds up to max attempts`
  - `connectors/python/tests/test_client.py::test_retries_429_and_503_waiting_for_retry_after_then_backoff`
  - `connectors/python/tests/test_client.py::test_backoff_without_retry_after_is_one_two_four_seconds_up_to_max_attempts`
  - `connectors/go/client_test.go::TestRetries429And503WaitingForRetryAfterThenBackoff`
  - `connectors/go/client_test.go::TestBackoffWithoutRetryAfterIsOneTwoFourSecondsUpToMaxAttempts`
  - `connectors/go/client_test.go::TestRetryMaxWaitStopsBeforeAWaitThatWouldPassIt`
  - `connectors/php/tests/ClientTest.php::testRetries429And503WaitingForRetryAfterThenBackoff`
  - `connectors/php/tests/ClientTest.php::testBackoffWithoutRetryAfterIsOneTwoFourSecondsUpToMaxAttempts`
  - `connectors/php/tests/RealHttpTest.php::testAnErrorResponseBecomesATabaExceptionWithItsHeaders`
  - `connectors/ruby/test/client_test.rb::test_retries_429_and_503_waiting_for_retry_after_then_backoff`
  - `connectors/ruby/test/client_test.rb::test_backoff_without_retry_after_is_one_two_four_seconds_up_to_max_attempts`

---

### UC-CNT-011

**Caso:** Num `503` de operação que cria ou apaga tópico, o `409` `topic.already-exists` e o `404` da repetição contam como sucesso.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::after_a_503_a_409_on_create_and_a_404_on_delete_count_as_success`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::without_a_previous_503_a_409_or_404_is_a_plain_error`
  - `connectors/rust/client/src/client/tests.rs::after_a_503_a_409_on_create_and_a_404_on_delete_count_as_success`
  - `connectors/rust/client/src/client/tests.rs::without_a_previous_503_a_409_or_404_is_a_plain_error`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::afterA503A409OnCreateAndA404OnDeleteCountAsSuccess`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::withoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/node/test/client.test.js::after a 503 a 409 on create and a 404 on delete count as success`
  - `connectors/node/test/client.test.js::without a previous 503 a 409 or a 404 is a plain error`
  - `connectors/python/tests/test_client.py::test_after_a_503_a_409_on_create_and_a_404_on_delete_count_as_success`
  - `connectors/python/tests/test_client.py::test_without_a_previous_503_a_409_or_a_404_is_a_plain_error`
  - `connectors/go/client_test.go::TestAfterA503A409OnCreateAndA404OnDeleteCountAsSuccess`
  - `connectors/go/client_test.go::TestWithoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/php/tests/ClientTest.php::testAfterA503A409OnCreateAndA404OnDeleteCountAsSuccess`
  - `connectors/php/tests/ClientTest.php::testWithoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/ruby/test/client_test.rb::test_after_a_503_a_409_on_create_and_a_404_on_delete_count_as_success`
  - `connectors/ruby/test/client_test.rb::test_without_a_previous_503_a_409_or_a_404_is_a_plain_error`

---

### UC-CNT-012

**Caso:** `502` e `504` só são repetidos na publicação em fila FIFO; fora dela o erro sobe sem repetir.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::gateway_errors_are_only_repeated_when_publishing_to_a_fifo`
  - `connectors/rust/client/src/client/tests.rs::gateway_errors_are_only_repeated_when_publishing_to_a_fifo`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::gatewayErrorsAreOnlyRepeatedWhenPublishingToAFifo`
  - `connectors/node/test/client.test.js::gateway errors are only repeated when publishing to a fifo`
  - `connectors/python/tests/test_client.py::test_gateway_errors_are_only_repeated_when_publishing_to_a_fifo`
  - `connectors/go/client_test.go::TestGatewayErrorsAreOnlyRepeatedWhenPublishingToAFIFO`
  - `connectors/php/tests/ClientTest.php::testGatewayErrorsAreOnlyRepeatedWhenPublishingToAFifo`
  - `connectors/ruby/test/client_test.rb::test_gateway_errors_are_only_repeated_when_publishing_to_a_fifo`

---

### UC-CNT-013

**Caso:** Falha de rede **antes** de enviar o corpo (recusa de conexão, DNS) é repetida como um `503`; **depois** de enviar o corpo não é repetida.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::network_failure_before_sending_is_repeated_and_after_is_not`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_real_refused_connection_is_a_network_error_after_the_attempts`
  - `connectors/rust/client/src/client/tests.rs::network_failure_before_sending_is_repeated_and_after_is_not`
  - `connectors/rust/client/src/http/tests.rs::tells_apart_a_connection_closed_before_any_byte_and_after_some`
  - `connectors/rust/client/src/transport/tests.rs::a_refused_connection_is_a_failure_before_sending`
  - `connectors/rust/client/src/transport/tests.rs::a_silent_server_times_out_after_the_request_was_sent`
  - `connectors/rust/client/src/transport/tests.rs::a_connection_dropped_mid_response_is_an_io_failure`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::networkFailureAfterSendingIsNotRepeated`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aRefusedConnectionIsRepeatedAndThenANetworkError`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aRefusedConnectionSucceedsWhenTheNodeComesBack`
  - `connectors/node/test/client.test.js::network failure before sending is repeated and after is not`
  - `connectors/node/test/client.test.js::a refused connection is repeated and then succeeds when the node comes back`
  - `connectors/python/tests/test_client.py::test_network_failure_after_sending_is_not_repeated`
  - `connectors/python/tests/test_client.py::test_a_refused_connection_is_repeated_and_then_a_network_error`
  - `connectors/python/tests/test_client.py::test_a_refused_connection_succeeds_when_the_node_comes_back`
  - `connectors/go/client_test.go::TestANetworkFailureAfterSendingIsNotRepeated`
  - `connectors/go/client_test.go::TestARefusedConnectionIsRepeatedAndThenANetworkError`
  - `connectors/go/client_test.go::TestARefusedConnectionSucceedsWhenTheNodeComesBack`
  - `connectors/php/tests/ClientTest.php::testANetworkFailureAfterSendingIsNotRepeated`
  - `connectors/php/tests/ClientTest.php::testARefusedConnectionIsRepeatedAndThenANetworkError`
  - `connectors/php/tests/ClientTest.php::testARefusedConnectionSucceedsWhenTheNodeComesBack`
  - `connectors/php/tests/RealHttpTest.php::testARefusedConnectionIsARetriedNetworkErrorOfTheRealTransport`
  - `connectors/ruby/test/client_test.rb::test_a_network_failure_after_sending_is_not_repeated`
  - `connectors/ruby/test/client_test.rb::test_a_refused_connection_is_repeated_and_then_a_network_error`
  - `connectors/ruby/test/client_test.rb::test_a_refused_connection_succeeds_when_the_node_comes_back`

---

### UC-CNT-014

**Caso:** Qualquer `4xx` (menos `429`) nunca é repetido.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::without_a_previous_503_a_409_or_404_is_a_plain_error`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_4xx_other_than_429_is_never_repeated`
  - `connectors/rust/client/src/client/tests.rs::without_a_previous_503_a_409_or_404_is_a_plain_error`
  - `connectors/rust/client/src/client/tests.rs::a_4xx_other_than_429_is_never_repeated`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::withoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::a4xxOtherThan429IsNeverRepeated`
  - `connectors/node/test/client.test.js::without a previous 503 a 409 or a 404 is a plain error`
  - `connectors/node/test/client.test.js::a 4xx other than 429 is never repeated`
  - `connectors/python/tests/test_client.py::test_without_a_previous_503_a_409_or_a_404_is_a_plain_error`
  - `connectors/python/tests/test_client.py::test_a_4xx_other_than_429_is_never_repeated`
  - `connectors/go/client_test.go::TestWithoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/go/client_test.go::TestA4xxOtherThan429IsNeverRepeated`
  - `connectors/php/tests/ClientTest.php::testWithoutAPrevious503A409OrA404IsAPlainError`
  - `connectors/php/tests/ClientTest.php::testA4xxOtherThan429IsNeverRepeated`
  - `connectors/ruby/test/client_test.rb::test_without_a_previous_503_a_409_or_a_404_is_a_plain_error`
  - `connectors/ruby/test/client_test.rb::test_a_4xx_other_than_429_is_never_repeated`

---

### UC-CNT-015

**Caso:** O `body` da mensagem sai como **bytes**  
**Então:** JSON vira o texto JSON tal qual veio; `text/*` em UTF-8 vira a string em UTF-8; `bodyEncoding: base64` vira os bytes decodificados.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::text_json_and_binary_bodies_come_back_as_the_same_bytes`
  - `connectors/rust/client/src/client/tests.rs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::messagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/node/test/client.test.js::messages come back as bytes for json text and base64`
  - `connectors/python/tests/test_client.py::test_messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/go/client_test.go::TestMessagesComeBackAsBytesForJSONTextAndBase64`
  - `connectors/php/tests/ClientTest.php::testMessagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/ruby/test/client_test.rb::test_messages_come_back_as_bytes_for_json_text_and_base64`

---

### UC-CNT-016

**Caso:** A `Message` traz `id`, `contentType`, `receiptToken`, `deliveryCount`, `publishedAt`, `invisibleUntil` e, quando vierem, `groupId`, `deduplicationId`, `deadLetteredAt` e `deadLetterReason`; campos desconhecidos na resposta são ignorados.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/rust/client/src/client/tests.rs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::messagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/node/test/client.test.js::messages come back as bytes for json text and base64`
  - `connectors/python/tests/test_client.py::test_messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/go/client_test.go::TestMessagesComeBackAsBytesForJSONTextAndBase64`
  - `connectors/php/tests/ClientTest.php::testMessagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/ruby/test/client_test.rb::test_messages_come_back_as_bytes_for_json_text_and_base64`

---

### UC-CNT-017

**Caso:** Uma só forma de erro por conector, com `status`, `code`, `message`, `requestId`, `retryAfter` e `details`; erro de rede e de tempo têm `status` zero e `code` `client.network` ou `client.timeout`.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_timeout_is_not_repeated_and_is_a_client_side_error`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_error_carries_the_error_response_fields_and_the_headers`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::a_non_json_error_still_reports_a_status_code`
  - `connectors/rust/client/src/client/tests.rs::a_timeout_after_sending_is_not_repeated`
  - `connectors/rust/client/src/client/tests.rs::the_error_carries_the_error_response_fields`
  - `connectors/rust/client/src/client/tests.rs::retry_after_and_request_id_come_from_the_headers_and_a_non_json_error_still_reports`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aTimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aNonJsonErrorStillReportsAStatusCode`
  - `connectors/node/test/client.test.js::a timeout is not repeated and is a client side error`
  - `connectors/node/test/client.test.js::the error carries the error response fields and the headers`
  - `connectors/node/test/client.test.js::a non json error still reports a status code`
  - `connectors/python/tests/test_client.py::test_a_timeout_is_not_repeated_and_is_a_client_side_error`
  - `connectors/python/tests/test_client.py::test_the_error_carries_the_error_response_fields_and_the_headers`
  - `connectors/python/tests/test_client.py::test_a_non_json_error_still_reports_a_status_code`
  - `connectors/go/client_test.go::TestATimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/go/client_test.go::TestTheErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/go/client_test.go::TestANonJSONErrorStillReportsAStatusCode`
  - `connectors/php/tests/ClientTest.php::testATimeoutIsNotRepeatedAndIsAClientSideError`
  - `connectors/php/tests/ClientTest.php::testTheErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/php/tests/ClientTest.php::testANonJsonErrorStillReportsAStatusCode`
  - `connectors/php/tests/RealHttpTest.php::testAnErrorResponseBecomesATabaExceptionWithItsHeaders`
  - `connectors/ruby/test/client_test.rb::test_a_timeout_is_not_repeated_and_is_a_client_side_error`
  - `connectors/ruby/test/client_test.rb::test_the_error_carries_the_error_response_fields_and_the_headers`
  - `connectors/ruby/test/client_test.rb::test_a_non_json_error_still_reports_a_status_code`

---

### UC-CNT-018

**Caso:** O conector envia `Accept: application/json`, `User-Agent` e, se informados, `X-Request-Id` e `traceparent`, e lê `Retry-After` e `X-Request-Id` da resposta.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::headers_carry_the_agent_and_the_optional_ids`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_error_carries_the_error_response_fields_and_the_headers`
  - `connectors/rust/client/src/client/tests.rs::headers_carry_the_token_the_agent_and_the_optional_ids`
  - `connectors/rust/client/src/client/tests.rs::retry_after_and_request_id_come_from_the_headers_and_a_non_json_error_still_reports`
  - `connectors/rust/client/src/client/tests.rs::the_reply_exposes_the_request_id_header`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::headersCarryTheAgentAndTheOptionalIds`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/node/test/client.test.js::headers carry the agent and the optional ids`
  - `connectors/node/test/client.test.js::the error carries the error response fields and the headers`
  - `connectors/python/tests/test_client.py::test_headers_carry_the_agent_and_the_optional_ids`
  - `connectors/python/tests/test_client.py::test_the_error_carries_the_error_response_fields_and_the_headers`
  - `connectors/go/client_test.go::TestHeadersCarryTheAgentAndTheOptionalIDs`
  - `connectors/go/client_test.go::TestTheErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/php/tests/ClientTest.php::testHeadersCarryTheAgentAndTheOptionalIds`
  - `connectors/php/tests/ClientTest.php::testTheErrorCarriesTheErrorResponseFieldsAndTheHeaders`
  - `connectors/ruby/test/client_test.rb::test_headers_carry_the_agent_and_the_optional_ids`
  - `connectors/ruby/test/client_test.rb::test_the_error_carries_the_error_response_fields_and_the_headers`

---

### UC-CNT-019

**Caso:** HTTP/1.1 com conexão persistente quando a biblioteca HTTP oferece sem custo; sem HTTP/2.  
**Nível:** K  
**Testes:**
  - `connectors/rust/client/src/transport/tests.rs::sends_http_1_1_over_a_plain_socket_and_reads_the_reply`

---

### UC-CNT-020

**Caso:** Segurança de thread  
**Então:** o cliente é seguro para uso concorrente em Java, C#, Go, Rust e Node; em C, C++, Python, PHP e Ruby vale um cliente por thread, e o README de cada pasta diz como.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::many_threads_can_use_one_client_at_the_same_time`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::cancelling_the_token_cancels_the_call_without_a_client_error`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::many_parallel_publishers_share_one_client`
  - `connectors/rust/client/src/client/tests.rs::the_client_is_safe_to_share_between_threads`
  - `connectors/rust/client/src/client/tests.rs::many_threads_can_use_one_client_at_the_same_time`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::manyThreadsCanUseOneClientAtTheSameTime`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::interruptingTheThreadCancelsTheCallWithoutAClientError`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::cancellingTheFutureInterruptsTheAsyncCall`
  - `connectors/node/test/client.test.js::many concurrent calls can use one client at the same time`
  - `connectors/node/test/client.test.js::aborting the signal cancels the call without a client error`
  - `connectors/python/tests/test_client.py::test_many_threads_can_use_one_client_at_the_same_time`
  - `connectors/python/tests/test_client.py::test_cancelling_the_token_cancels_the_call_without_a_client_error`
  - `connectors/python/tests/test_client.py::test_cancelling_the_task_cancels_the_call_in_flight`
  - `connectors/go/client_test.go::TestManyGoroutinesCanUseOneClientAtTheSameTime`
  - `connectors/go/client_test.go::TestCancellingTheContextCancelsTheCallWithoutAClientError`
  - `connectors/php/tests/RealHttpTest.php::testCancellingATokenEndsALongPollingWithoutAClientError`
  - `connectors/ruby/test/client_test.rb::test_many_threads_can_use_one_client_at_the_same_time`
  - `connectors/ruby/test/client_test.rb::test_cancelling_the_token_cancels_the_call_without_a_client_error`

---

### UC-CNT-021

**Caso:** O leitor de JSON mínimo passa o conjunto comum de documentos de `contrato/fixtures/` (escapes, Unicode e pares substitutos, números grandes, aninhamento profundo, espaços e quebras de linha, valores vazios) e entrega o `body` como trecho de texto sem reserializar.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::skips_every_kind_of_value`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::rejects_malformed_documents`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::deep_nesting_is_bounded_not_a_stack_overflow`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::object_fields_give_the_raw_text_of_each_value`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::decodes_escapes_unicode_and_surrogate_pairs`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::quote_round_trips_through_decode`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::array_items_split_values_with_nested_commas`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::fields_look_up_typed_values_and_ignore_unknown_ones`
  - `connectors/rust/client/src/json/tests.rs::skips_every_kind_of_value`
  - `connectors/rust/client/src/json/tests.rs::rejects_malformed_documents`
  - `connectors/rust/client/src/json/tests.rs::deep_nesting_is_bounded_not_a_stack_overflow`
  - `connectors/rust/client/src/json/tests.rs::object_fields_give_the_raw_text_of_each_value`
  - `connectors/rust/client/src/json/tests.rs::decodes_escapes_unicode_and_surrogate_pairs`
  - `connectors/rust/client/src/json/tests.rs::quote_round_trips_through_decode`
  - `connectors/rust/client/src/json/tests.rs::array_items_split_values_with_nested_commas`

---

### UC-CNT-022

**Caso:** O base64 próprio (C, C++, Rust) codifica e decodifica como o padrão, inclusive com preenchimento (`=`) e bytes arbitrários.  
**Nível:** K  
**Testes:**
  - `connectors/rust/client/src/base64/tests.rs::matches_the_rfc_4648_vectors`
  - `connectors/rust/client/src/base64/tests.rs::round_trips_arbitrary_bytes_and_the_png_header`
  - `connectors/rust/client/src/base64/tests.rs::accepts_missing_padding_and_rejects_garbage`

---

### UC-CNT-023

**Caso:** Sem dependências externas além da biblioteca-padrão da linguagem (no C, só a `libcurl`); no C++ o cabeçalho único embrulha a `libtaba`.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/PackagingTests.cs::the_only_package_is_the_reference_assemblies_for_the_classic_target`
  - `connectors/rust/client/src/client/tests.rs::the_only_dependencies_are_rustls_and_its_root_certificates`

---

### UC-CNT-024

**Caso:** O código compila e passa os testes **na versão-base e na mais recente** da linguagem, sem usar recurso posterior à versão-base.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/PackagingTests.cs::the_library_targets_classic_and_modern_dotnet_in_csharp_7_3`

---

### UC-CNT-025

**Caso:** O texto vai e volta sempre em UTF-8, de forma explícita, qualquer que seja o *charset* local.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::quote_round_trips_through_decode`
  - `connectors/rust/client/src/json/tests.rs::quote_round_trips_through_decode`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::publishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::messagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/node/test/client.test.js::publish sends raw bytes with content type and query`
  - `connectors/node/test/client.test.js::messages come back as bytes for json text and base64`
  - `connectors/python/tests/test_client.py::test_publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/python/tests/test_client.py::test_messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/go/client_test.go::TestPublishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/go/client_test.go::TestMessagesComeBackAsBytesForJSONTextAndBase64`
  - `connectors/php/tests/ClientTest.php::testPublishSendsRawBytesWithContentTypeAndQuery`
  - `connectors/php/tests/ClientTest.php::testMessagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/ruby/test/client_test.rb::test_publish_sends_raw_bytes_with_content_type_and_query`
  - `connectors/ruby/test/client_test.rb::test_messages_come_back_as_bytes_for_json_text_and_base64`

---

### UC-CNT-026

**Caso:** As fixtures de cada rota conferem a requisição montada e a leitura de uma resposta pronta  
**Então:** `ErrorResponse`, `Page<T>`, corpo JSON, texto e base64, e o `Retry-After`.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::an_invalid_answer_is_an_invalid_response_error_and_not_a_crash`
  - `connectors/rust/client/src/client/tests.rs::messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/rust/client/src/http/tests.rs::encodes_a_request_with_host_length_and_close`
  - `connectors/rust/client/src/http/tests.rs::a_get_without_body_has_no_content_length_and_post_without_body_has_zero`
  - `connectors/rust/client/src/http/tests.rs::reads_a_response_with_content_length`
  - `connectors/rust/client/src/http/tests.rs::reads_a_chunked_response_with_extensions_and_trailers`
  - `connectors/rust/client/src/http/tests.rs::reads_until_close_when_there_is_no_length_and_skips_100_continue`
  - `connectors/rust/client/src/http/tests.rs::no_content_has_no_body`
  - `connectors/rust/client/src/http/tests.rs::rejects_malformed_responses`
  - `connectors/rust/client/src/http/tests.rs::builds_a_target_with_encoded_query`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::messagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::anInvalidAnswerIsAnInvalidResponseErrorAndNotACrash`
  - `connectors/node/test/client.test.js::messages come back as bytes for json text and base64`
  - `connectors/node/test/client.test.js::an invalid answer is an invalid response error and not a crash`
  - `connectors/python/tests/test_client.py::test_messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/python/tests/test_client.py::test_an_invalid_answer_is_an_invalid_response_error_and_not_a_crash`
  - `connectors/go/client_test.go::TestMessagesComeBackAsBytesForJSONTextAndBase64`
  - `connectors/go/client_test.go::TestAnInvalidAnswerIsAnInvalidResponseErrorAndNotACrash`
  - `connectors/php/tests/ClientTest.php::testMessagesComeBackAsBytesForJsonTextAndBase64`
  - `connectors/php/tests/ClientTest.php::testAnInvalidAnswerIsAnInvalidResponseErrorAndNotACrash`
  - `connectors/ruby/test/client_test.rb::test_messages_come_back_as_bytes_for_json_text_and_base64`
  - `connectors/ruby/test/client_test.rb::test_an_invalid_answer_is_an_invalid_response_error_and_not_a_crash`

---

### UC-CNT-027

**Caso:** Os cenários de integração passam contra um Taba em modo desenvolvimento  
**Então:** criar tópico, publicar, consumir com long polling, ack, invisibilidade, fila FIFO com duplicata, distribuidor com falha parcial e token sem permissão.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::a_topic_can_be_created_read_listed_updated_and_deleted`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::a_message_is_published_consumed_and_acked_once`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::text_json_and_binary_bodies_come_back_as_the_same_bytes`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::the_server_refuses_a_body_that_is_not_the_declared_json`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::long_polling_waits_on_an_empty_queue_and_returns_as_soon_as_a_message_arrives`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::an_unacked_message_is_invisible_until_released_and_then_comes_back`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::a_fifo_queue_reports_a_duplicate_and_keeps_the_order_inside_a_group`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::a_distributor_copies_to_each_matching_queue_and_a_partial_failure_is_not_an_error`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::the_shared_queue_created_by_the_script_works_with_the_application_token`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::a_token_without_the_permission_or_outside_its_prefixes_is_refused`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::subscribe_handles_and_acks_every_message_until_cancelled`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::many_parallel_publishers_share_one_client`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::auto_create_makes_the_queue_on_consume`

---

### UC-CNT-028

**Caso:** Cada conector declara a versão do contrato da API que implementa, e ignora campos novos que o servidor acrescente.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::unknown_fields_in_responses_are_ignored_and_the_contract_version_is_declared`
  - `connectors/csharp/Taba.Client.Tests/JsonTests.cs::fields_look_up_typed_values_and_ignore_unknown_ones`
  - `connectors/rust/client/src/client/tests.rs::unknown_fields_in_responses_are_ignored`
  - `connectors/rust/client/src/json/tests.rs::fields_look_up_typed_values_and_ignore_unknown_ones`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::unknownFieldsInResponsesAreIgnoredAndTheContractVersionIsDeclared`
  - `connectors/node/test/client.test.js::unknown fields in responses are ignored and the contract version is declared`
  - `connectors/python/tests/test_client.py::test_unknown_fields_in_responses_are_ignored_and_the_contract_version_is_declared`
  - `connectors/go/client_test.go::TestUnknownFieldsInResponsesAreIgnoredAndTheContractVersionIsDeclared`
  - `connectors/php/tests/ClientTest.php::testUnknownFieldsInResponsesAreIgnoredAndTheContractVersionIsDeclared`
  - `connectors/ruby/test/client_test.rb::test_unknown_fields_in_responses_are_ignored_and_the_contract_version_is_declared`

---

### UC-CNT-029

**Caso:** `updateTopic` sai como `PATCH` de verdade, sem `X-HTTP-Method-Override`, em cada conector, e o conector não faz conexão HTTP própria para esse verbo.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_nine_operations_build_the_expected_routes`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::update_topic_is_a_real_patch_without_a_method_override_header`
  - `connectors/csharp/Taba.Client.Tests/PackagingTests.cs::patch_uses_the_http_method_and_never_the_override_header`
  - `connectors/rust/client/src/client/tests.rs::topic_operations_build_the_expected_routes`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theNineOperationsBuildTheExpectedRoutes`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::updateTopicIsARealPatchWithoutAMethodOverrideHeader`
  - `connectors/node/test/client.test.js::the nine operations build the expected routes`
  - `connectors/node/test/client.test.js::update topic is a real PATCH without a method override header`
  - `connectors/python/tests/test_client.py::test_the_nine_operations_build_the_expected_routes`
  - `connectors/python/tests/test_client.py::test_update_topic_is_a_real_patch_without_a_method_override_header`
  - `connectors/go/client_test.go::TestTheNineOperationsBuildTheExpectedRoutes`
  - `connectors/php/tests/ClientTest.php::testTheNineOperationsBuildTheExpectedRoutes`
  - `connectors/ruby/test/client_test.rb::test_the_nine_operations_build_the_expected_routes`

---

### UC-CNT-030

**Caso:** O conector usa a TLS da plataforma, sem pilha de TLS própria (no Rust, o `rustls`), exige TLS 1.2 como mínimo (onde a biblioteca permite configurar) e **nunca** desliga a verificação do certificado.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/PackagingTests.cs::tls_is_the_platforms_and_certificate_checks_are_never_turned_off`
  - `connectors/rust/client/src/transport/tests.rs::tls_config_accepts_a_pem_ca_and_rejects_files_without_certificates`

---

### UC-CNT-031

**Caso:** O `subscribe(handler)` (long polling, chamada do handler e ack automático).  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::subscribe_acks_only_what_the_handler_accepted_and_stops_on_cancel`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_sync_subscribe_blocks_until_cancelled`
  - `connectors/csharp/Taba.Client.Tests/IntegrationTests.cs::subscribe_handles_and_acks_every_message_until_cancelled`
  - `connectors/rust/client/src/client/tests.rs::subscribe_acks_only_what_the_handler_accepted_and_stops_on_demand`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::subscribeAcksOnlyWhatTheHandlerAcceptedAndStopsOnClose`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::subscribeEndsWithoutAnErrorWhenClosedDuringTheLongPolling`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aServerErrorWhileSubscribingEndsTheLoopAndSurfacesInTheCompletion`
  - `connectors/node/test/client.test.js::subscribe acks only what the handler accepted and stops on abort`
  - `connectors/node/test/client.test.js::subscribe ends without an error when aborted during the long polling`
  - `connectors/python/tests/test_client.py::test_subscribe_acks_only_what_the_handler_accepted_and_stops_on_cancel`
  - `connectors/python/tests/test_client.py::test_subscribe_returns_without_an_error_when_cancelled_during_the_long_polling`
  - `connectors/python/tests/test_client.py::test_the_async_subscribe_acks_only_what_the_handler_accepted_and_stops_when_the_task_is_cancelled`
  - `connectors/go/client_test.go::TestSubscribeAcksOnlyWhatTheHandlerAcceptedAndStopsOnCancel`
  - `connectors/go/client_test.go::TestSubscribeReturnsWithoutAnErrorWhenCancelledDuringTheLongPolling`
  - `connectors/php/tests/ClientTest.php::testSubscribeAcksOnlyWhatTheHandlerAcceptedAndStopsOnCancel`
  - `connectors/php/tests/ClientTest.php::testSubscribeReturnsWithoutAnErrorWhenCancelledDuringTheLongPolling`
  - `connectors/ruby/test/client_test.rb::test_subscribe_acks_only_what_the_handler_accepted_and_stops_on_cancel`
  - `connectors/ruby/test/client_test.rb::test_subscribe_returns_without_an_error_when_cancelled_during_the_long_polling`

---

### UC-CNT-032

**Caso:** Nas linguagens com modelo assíncrono (C#, Java, Python 3.5+, Node.js, Go e Rust), as nove operações têm a forma assíncrona, com a mesma montagem de requisição, a mesma repetição de chamadas, o mesmo tempo limite do `consume` e os mesmos erros da síncrona. C, C++, PHP e Ruby só têm a síncrona.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_async_forms_do_the_same_as_the_sync_ones`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::every_operation_has_a_sync_and_an_async_form`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::theAsyncFormsDoTheSameAsTheSyncOnes`
  - `connectors/node/test/client.test.js::every operation is asynchronous and returns a promise`
  - `connectors/python/tests/test_client.py::test_the_async_forms_do_the_same_as_the_sync_ones`
  - `connectors/python/tests/test_client.py::test_errors_and_retries_are_the_same_in_the_async_client`

---

### UC-CNT-033

**Caso:** Nas linguagens com serialização na plataforma (C#, Java, Go, Node.js, Python...), `publishJson(topic, objeto)` serializa o objeto (serializador padrão ou o da configuração) e publica como `application/json`; o JSON pronto vai em `publishRawJson`.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::publish_json_serializes_the_object_and_sends_it_as_json`
  - `connectors/rust/client/src/client/handlers/tests.rs::publish_object_serializes_and_sends_json`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::publishJsonSerializesTheObjectAndSendsItAsJson`
  - `connectors/node/test/client.test.js::publish json serializes the object and sends it as json`
  - `connectors/python/tests/test_client.py::test_publish_json_serializes_the_object_and_sends_it_as_json`
  - `connectors/go/client_test.go::TestPublishJSONSerializesTheObjectAndSendsItAsJSON`
  - `connectors/php/tests/ClientTest.php::testPublishJsonSerializesTheValueAndSendsItAsJson`
  - `connectors/ruby/test/client_test.rb::test_publish_json_serializes_the_value_and_sends_it_as_json`

---

### UC-CNT-034

**Caso:** `consume(topic, opções, handler)` (e `consume<T>`, com o corpo já deserializado; corpo que não é um `T` dá `client.invalid-response` sem apagar) entrega cada mensagem, com todas as propriedades, a um contexto com `delete` (padrão `true`  
**Então:** apaga se o `handler` termina sem erro; `false` deixa na fila; erro não apaga e sobe) e `changeVisibility`; enquanto o `handler` roda, uma tarefa renova a invisibilidade a cada um terço dela, e o valor mudado pelo `handler` vale para as renovações seguintes.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::consume_with_a_handler_deletes_by_default_and_keeps_the_message_when_asked_or_when_it_fails`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::consume_with_a_handler_renews_the_visibility_while_it_runs_and_lets_it_change_it`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::consume_of_t_hands_over_the_deserialized_body_and_refuses_a_body_that_is_not_a_t`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_sync_consume_with_a_handler_works_like_the_async_one`
  - `connectors/rust/client/src/client/handlers/tests.rs::consume_with_deletes_by_default_keeps_on_request_and_never_after_an_error`
  - `connectors/rust/client/src/client/handlers/tests.rs::consume_with_renews_the_visibility_while_the_handler_runs_and_lets_it_change`
  - `connectors/rust/client/src/client/handlers/tests.rs::change_visibility_in_the_handler_becomes_the_renewal_value`
  - `connectors/rust/client/src/client/handlers/tests.rs::consume_typed_hands_over_the_deserialized_body_and_refuses_a_body_that_is_not_a_t`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::consumeWithAHandlerDeletesByDefaultAndKeepsTheMessageWhenAskedOrWhenItFails`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::consumeWithAHandlerRenewsTheVisibilityWhileItRunsAndLetsItChangeIt`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::aRefusedRenewalMarksTheLeaseAsLostAndTheDeleteIsTolerated`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::consumeOfTHandsOverTheDeserializedBodyAndRefusesABodyThatIsNotAT`
  - `connectors/node/test/client.test.js::consume with a handler deletes by default and keeps the message when asked or when it fails`
  - `connectors/node/test/client.test.js::consume with a handler renews the visibility while it runs and lets it change it`
  - `connectors/node/test/client.test.js::a refused renewal marks the lease as lost and the delete is tolerated`
  - `connectors/node/test/client.test.js::consume json hands over the parsed body and refuses a body that is not json`
  - `connectors/python/tests/test_client.py::test_consume_with_a_handler_deletes_by_default_and_keeps_the_message_when_asked_or_when_it_fails`
  - `connectors/python/tests/test_client.py::test_consume_with_a_handler_renews_the_visibility_while_it_runs_and_lets_it_change_it`
  - `connectors/python/tests/test_client.py::test_a_refused_renewal_marks_the_lease_as_lost_and_the_delete_is_tolerated`
  - `connectors/python/tests/test_client.py::test_consume_json_hands_over_the_parsed_body_and_refuses_a_body_that_is_not_json`
  - `connectors/python/tests/test_client.py::test_the_async_consume_with_renews_the_visibility_and_deletes_when_the_handler_returns`
  - `connectors/go/client_test.go::TestConsumeWithAHandlerDeletesByDefaultAndKeepsTheMessageWhenAskedOrWhenItFails`
  - `connectors/go/client_test.go::TestConsumeWithAHandlerRenewsTheVisibilityWhileItRunsAndLetsItChangeIt`
  - `connectors/go/client_test.go::TestARefusedRenewalMarksTheLeaseAsLostAndTheDeleteIsTolerated`
  - `connectors/php/tests/ClientTest.php::testConsumeWithAHandlerDeletesByDefaultAndKeepsTheMessageWhenAskedOrWhenItFails`
  - `connectors/php/tests/ClientTest.php::testTheHandlerCanChangeTheVisibilityAndATolerated404ofTheDelete`
  - `connectors/php/tests/ClientTest.php::testConsumeJsonHandsOverTheParsedBodyAndRefusesABodyThatIsNotJson`
  - `connectors/ruby/test/client_test.rb::test_consume_with_a_handler_deletes_by_default_and_keeps_the_message_when_asked_or_when_it_fails`
  - `connectors/ruby/test/client_test.rb::test_consume_with_a_handler_renews_the_visibility_while_it_runs_and_lets_it_change_it`
  - `connectors/ruby/test/client_test.rb::test_a_refused_renewal_marks_the_lease_as_lost_and_the_delete_is_tolerated`
  - `connectors/ruby/test/client_test.rb::test_consume_json_hands_over_the_parsed_body_and_refuses_a_body_that_is_not_json`

---

### UC-CNT-035

**Caso:** Na linguagem com contêiner de injeção de dependência e opções (C#  
**Então:** `AddTabaClient`), o cliente é registrado como *singleton* da interface, com a configuração vinda do mecanismo de opções (código, `appsettings.json` ou `Configure`), o serializador do contêiner vale quando a configuração não traz um, e o endereço inválido falha com `client.invalid-config` ao resolver o cliente.  
**Nível:** K  
**Testes:**
  - `connectors/csharp/Taba.Client.Tests/DependencyInjectionTests.cs::add_taba_client_registers_one_singleton_with_the_config_from_code`
  - `connectors/csharp/Taba.Client.Tests/DependencyInjectionTests.cs::add_taba_client_binds_a_configuration_section_and_uses_a_registered_serializer`
  - `connectors/csharp/Taba.Client.Tests/DependencyInjectionTests.cs::add_taba_client_with_a_section_path_reads_the_configuration_only_when_the_client_is_resolved`
  - `connectors/csharp/Taba.Client.Tests/DependencyInjectionTests.cs::an_invalid_base_url_fails_when_the_client_is_resolved_with_client_invalid_config`

---

### UC-CNT-036

**Caso:** O driver do OpenMessaging Benchmark (`connectors/omb`) cria um tópico do OMB como um **distribuidor** do Taba com o nome do tópico e o prefixo `<tópico>-`, e cada assinatura como uma **fila** `<tópico>-<assinatura>` criada antes da primeira publicação; o prefixo de nome de tópico do driver é `omb`.  
**Então:** toda assinatura recebe toda mensagem publicada no tópico, cada cópia com o próprio `id`; o driver apaga as filas e o distribuidor ao fechar.  
**Nível:** K  
**Testes:**
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::theTopicPrefixIsOmb`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverIntegrationTest.java::everySubscriptionReceivesEveryMessageAndTheTimestampComesBack`

---

### UC-CNT-037

**Caso:** Vários consumidores do OMB são criados para a mesma assinatura do driver.  
**Então:** eles leem a mesma fila e disputam as mensagens dela: cada mensagem vai a um deles e nenhuma se perde.  
**Nível:** K  
**Testes:**
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverIntegrationTest.java::consumersOfTheSameSubscriptionShareTheMessages`

---

### UC-CNT-038

**Caso:** O driver do OMB publica com chave de mensagem (ou sem ela) nos modos `ordering: none` e `ordering: per-key`.  
**Então:** a chave é o `groupId`; com `none` a fila é comum e a mensagem sem chave não tem grupo; com `per-key` a fila é FIFO, cada chave é entregue na ordem de publicação e a mensagem sem chave recebe `p0`..`p<partições-1>` em rodízio. O número de partições do OMB não cria nada no Taba.  
**Nível:** K  
**Testes:**
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::theKeyIsTheGroupWhenThereIsOne`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::withoutKeyThereIsNoGroupInAnOrdinaryQueue`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::withoutKeyPerKeyRotatesOverThePartitionsAsGroups`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverIntegrationTest.java::perKeyKeepsTheOrderOfEachKey`

---

### UC-CNT-039

**Caso:** O OMB pede ao driver a hora de publicação de cada mensagem e o Taba não guarda atributo além do corpo.  
**Então:** o produtor grava o relógio dele (milissegundos, 8 bytes, big-endian) no começo do corpo e o consumidor o retira antes de chamar o callback do OMB, que recebe o payload original e essa hora; o corpo no servidor tem 8 bytes a mais que o payload do OMB.  
**Nível:** K  
**Testes:**
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::theStampComesOutOfTheBodyWithThePayloadIntact`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverIntegrationTest.java::everySubscriptionReceivesEveryMessageAndTheTimestampComesBack`

---

### UC-CNT-040

**Caso:** O YAML do driver do OMB tem um `ordering` diferente de `none` e `per-key`, um `consumer.waitTime` fora de 0 a 20 ou um `producer.inFlight` abaixo de 1.  
**Então:** o driver se recusa a iniciar com um erro que cita a chave.  
**Nível:** K  
**Testes:**
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverUnitTest.java::theConfigurationIsValidated`

---


### UC-CNT-041

**Caso:** Um conector publica, confirma e muda a invisibilidade em lote (`publishBatch`, `ackBatch`, `changeVisibilityBatch`), e o driver do OMB publica e confirma em lotes  
**Então:** uma requisição JSON com os bytes de cada corpo em base64 e as opções dadas; um resultado por item na ordem, um item que falhou com o código dele e sem exceção; as chamadas individuais não mudam; o driver manda os lotes cheios e o resto depois de `lingerMs`, e toda mensagem chega  
**Nível:** K  
**Testes:**
  - `connectors/rust/client/src/client/tests.rs::the_batches_send_one_json_and_read_one_result_per_item`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::the_batches_send_one_json_and_read_one_result_per_item`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::publishBatchSendsEachBodyInBase64AndReadsOneResultPerItem`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::ackBatchAndChangeVisibilityBatchSendTheReceiptsOfTheMessages`
  - `connectors/node/test/client.test.js::the batches send one JSON and read one result per item`
  - `connectors/python/tests/test_client.py::test_the_batches_send_one_json_and_read_one_result_per_item`
  - `connectors/go/client_test.go::TestTheBatchesSendOneJSONAndReadOneResultPerItem`
  - `connectors/php/tests/ClientTest.php::testTheBatchesSendOneJsonAndReadOneResultPerItem`
  - `connectors/ruby/test/client_test.rb::test_the_batches_send_one_json_and_read_one_result_per_item`
  - `connectors/omb/src/test/java/io/github/rafaelpontani/taba/omb/DriverIntegrationTest.java::aProducerInBatchesDeliversEveryMessageTheFullBatchesAndTheRestByTheLinger`

---

### UC-CNT-042

**Caso:** Um conector declara um tópico com `createOrUpdateTopic` (`create_or_update_topic`, `CreateOrUpdateTopicAsync`...), com ou sem `recreate` (`if-empty`, `always`)  
**Então:** `PUT /topics/{topic}` com o nome no caminho codificado e o corpo do `createTopic` sem `name`; `recreate` na query só quando dado (outro valor é `client.invalid-request`, nada é enviado); a resposta traz o tópico e o desfecho (`created` no `201`, `updated` no `200`, `recreated` no `201` com `Taba-Topic-Recreated: true`); `409 topic.immutable-mismatch` e `topic.not-empty` são erros com o código; depois de um `503` o `PUT` é repetido como as outras chamadas, sem regra `recover`; o `createTopic` não muda  
**Nível:** K  
**Testes:**
  - `connectors/rust/client/src/client/tests.rs::create_or_update_topic_puts_the_body_without_the_name_and_reads_the_outcome`
  - `connectors/rust/client/src/client/tests.rs::create_or_update_topic_fails_with_the_code_and_repeats_after_a_503`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::create_or_update_topic_puts_the_body_without_the_name_and_reads_the_outcome`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::create_or_update_topic_fails_with_the_code_and_repeats_after_a_503`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::createOrUpdateTopicPutsTheBodyWithoutTheNameAndReadsTheOutcome`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::createOrUpdateTopicFailsWithTheCodeAndRepeatsAfterA503`
  - `connectors/node/test/client.test.js::create or update topic puts the body without the name and reads the outcome`
  - `connectors/node/test/client.test.js::create or update topic fails with the code and repeats after a 503`
  - `connectors/python/tests/test_client.py::test_create_or_update_topic_puts_the_body_without_the_name_and_reads_the_outcome`
  - `connectors/python/tests/test_client.py::test_create_or_update_topic_fails_with_the_code_and_repeats_after_a_503`
  - `connectors/python/tests/test_client.py::test_the_async_client_creates_or_updates_and_deletes_only_if_empty`
  - `connectors/go/client_test.go::TestCreateOrUpdateTopicPutsTheBodyWithoutTheNameAndReadsTheOutcome`
  - `connectors/go/client_test.go::TestCreateOrUpdateTopicFailsWithTheCodeAndRepeatsAfterA503`
  - `connectors/php/tests/ClientTest.php::testCreateOrUpdateTopicPutsTheBodyWithoutTheNameAndReadsTheOutcome`
  - `connectors/php/tests/ClientTest.php::testCreateOrUpdateTopicFailsWithTheCodeAndRepeatsAfterA503`
  - `connectors/ruby/test/client_test.rb::test_create_or_update_topic_puts_the_body_without_the_name_and_reads_the_outcome`
  - `connectors/ruby/test/client_test.rb::test_create_or_update_topic_fails_with_the_code_and_repeats_after_a_503`

---

### UC-CNT-043

**Caso:** Um conector remove um tópico só se estiver vazio (`deleteTopic(name, {ifEmpty: true})`, `delete_topic(name, if_empty=True)`, `DeleteTopicIfEmpty`...)  
**Então:** `DELETE /topics/{topic}?ifEmpty=true`; uma fila com mensagens é o erro `409 topic.not-empty` e fica; o `deleteTopic` sem a opção não muda  
**Nível:** K  
**Testes:**
  - `connectors/rust/client/src/client/tests.rs::delete_topic_if_empty_sends_if_empty_and_a_queue_with_messages_is_an_error`
  - `connectors/csharp/Taba.Client.Tests/ClientTests.cs::delete_topic_if_empty_sends_if_empty_and_a_queue_with_messages_is_an_error`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TabaClientTest.java::deleteTopicIfEmptySendsIfEmptyAndAQueueWithMessagesIsAnError`
  - `connectors/node/test/client.test.js::delete topic if empty sends if empty and a queue with messages is an error`
  - `connectors/python/tests/test_client.py::test_the_async_client_creates_or_updates_and_deletes_only_if_empty`
  - `connectors/python/tests/test_client.py::test_delete_topic_if_empty_sends_if_empty_and_a_queue_with_messages_is_an_error`
  - `connectors/go/client_test.go::TestDeleteTopicIfEmptySendsIfEmptyAndAQueueWithMessagesIsAnError`
  - `connectors/php/tests/ClientTest.php::testDeleteTopicIfEmptySendsIfEmptyAndAQueueWithMessagesIsAnError`
  - `connectors/ruby/test/client_test.rb::test_delete_topic_if_empty_sends_if_empty_and_a_queue_with_messages_is_an_error`

### UC-CNT-044

**Caso:** O conector Go administra os tokens de acesso (`CreateToken`, `GetToken`, `ListTokens`/`ListAllTokens`, `UpdateToken`, `RevokeToken`), que o provider Terraform usa  
**Então:** `POST` e `GET /tokens` e `GET`, `PATCH` e `DELETE /tokens/{id}`, enviando só o que foi preenchido; o segredo vem só na resposta da criação; `UpdateToken` envia `expiresAt: null` para tirar o prazo; um `503 cluster.quorum-unavailable` na criação volta sem nova tentativa (o dono pode ter criado o token, e uma segunda tentativa poderia criar outro), enquanto os outros `503` se repetem; um `404` depois de um `503` na revogação conta como revogado  
**Nível:** K  
**Testes:**
  - `connectors/go/tokens_test.go::TestTheTokenCallsBuildTheExpectedRoutes`
  - `connectors/go/tokens_test.go::TestCreateTokenSendsOnlyWhatWasFilledAndReturnsTheSecret`
  - `connectors/go/tokens_test.go::TestCreateTokenDoesNotRepeatA503WhoseOwnerMayHaveCreatedIt`
  - `connectors/go/tokens_test.go::TestCreateTokenRepeatsA503ThatDidNotReachTheOwner`
  - `connectors/go/tokens_test.go::TestACreationAnswerWithoutTheSecretIsAnInvalidResponse`
  - `connectors/go/tokens_test.go::TestUpdateTokenSendsANullDeadlineAndADate`
  - `connectors/go/tokens_test.go::TestListAllTokensReadsEveryPage`
  - `connectors/go/tokens_test.go::TestAnExpiredOrRevokedTokenIsNotFoundAndARevokeAfterA503Succeeds`

---

### UC-CNT-045

**Caso:** Os conectores Rust e C# criam um stream e publicam registros nele (`create_stream`/`CreateStreamAsync`, `publish_record`, `publish_records`) ([53-streams.md](53-streams.md))  
**Então:** `POST /topics` com `type: "stream"` e só o que foi preenchido (`partitions`, `ttl`, `maxBytes`, `maxMessageBytes`); um registro vai com a chave (`groupId`), os cabeçalhos, a partição e `acks` (`quorum`, `leader`, `none`) na query; um lote JSON leva os cabeçalhos e a partição de cada item; a resposta traz a partição e o offset  
**Nível:** K  
**Testes:**
  - `connectors/rust/client/src/client/stream/tests.rs::create_stream_sends_the_type_and_only_what_was_filled_in`
  - `connectors/rust/client/src/client/stream/tests.rs::a_record_goes_with_its_key_headers_partition_and_acks_in_the_query`
  - `connectors/rust/client/src/client/stream/tests.rs::json_batch_items_carry_headers_and_partition`
  - `connectors/csharp/Taba.Client.Tests/StreamTests.cs::create_stream_and_publish_a_record_send_the_type_key_headers_partition_and_acks`

---

### UC-CNT-046

**Caso:** Os conectores Rust e C# codificam eles mesmos o RecordBatch v2 do Kafka e têm um produtor idempotente  
**Então:** `murmur2` e a partição de uma chave batem com o cliente Java do Kafka; o lote tem o tamanho, o magic, a contagem, o produtor e a sequência onde o Kafka os põe e um CRC-32C válido; um tipo de conteúdo que não é JSON vai como o cabeçalho `taba.content-type`; o produtor idempotente pede seu id a `POST /topics/{topic}/producers` e numera os lotes por partição, enviados como `application/vnd.taba.batch`  
**Nível:** K  
**Testes:**
  - `connectors/rust/client/src/client/stream/tests.rs::murmur2_and_the_partition_match_the_kafka_java_client`
  - `connectors/rust/client/src/client/stream/tests.rs::an_encoded_batch_is_a_record_batch_v2_with_a_valid_crc`
  - `connectors/rust/client/src/client/stream/tests.rs::an_idempotent_producer_numbers_its_batches_per_partition`
  - `connectors/csharp/Taba.Client.Tests/StreamTests.cs::murmur2_the_crc_and_the_batch_match_kafka`
  - `connectors/csharp/Taba.Client.Tests/StreamTests.cs::an_idempotent_producer_numbers_its_batches_per_partition`

---

### UC-CNT-047

**Caso:** Os conectores Rust e C# leem um stream: uma partição a partir de um offset, ou como membro de um grupo de consumidores; confirmam, movem o grupo, saem dele e listam as partições  
**Então:** `partition`, `offset` ou `from`, `maxMessages` e `waitTime` na query de uma leitura simples, que dá o próximo offset; uma leitura em grupo envia `consumerGroup`, `consumerId`, `autoOffsetReset` e `autoCommit` e dá as partições que o membro tem; a confirmação é o `DELETE` do registro com seu `receiptToken` (um registro lido sem grupo não tem o que confirmar); `PUT /topics/{topic}/offsets`, `DELETE /topics/{topic}/leases/{consumerId}` e `GET /topics/{topic}/partitions` (donos, offsets e o offset confirmado e o atraso de cada grupo)  
**Nível:** K  
**Testes:**
  - `connectors/rust/client/src/client/stream/tests.rs::a_plain_read_names_the_partition_and_where_to_start`
  - `connectors/rust/client/src/client/stream/tests.rs::a_group_read_commits_through_the_ack_route_and_moves_the_group`
  - `connectors/rust/client/src/client/stream/tests.rs::the_partitions_list_the_owners_offsets_and_lag`
  - `connectors/csharp/Taba.Client.Tests/StreamTests.cs::reads_commit_reset_leave_and_partitions_use_the_stream_routes`

---

### UC-CNT-048

**Caso:** O conector Go envia e lê `partitions` e `maxBytes` de um tópico stream (usados pelo provider Terraform)  
**Então:** `TopicRequest` e `TopicUpdate` os enviam só quando preenchidos (`TopicUpdate.MaxBytes` pode ser limpo com `null`), e `Topic` os lê de volta  
**Nível:** K  
**Testes:**
  - `connectors/go/client_test.go::TestAStreamTopicSendsAndReadsItsPartitionsAndMaxBytes`

### UC-CNT-049

**Caso:** A transação de um conector é um objeto montado em memória: uma só chamada com tudo dentro (as mensagens a resolver, as mensagens a publicar com os bytes em base64), que já nasce com um GUID v7 próprio; um commit que recebeu `502`, `503`, `504` ou nenhuma resposta é reenviado com o mesmo id e o mesmo conteúdo, uma recusa não é, `committing` não é erro, e o resultado pode ser perguntado pelo id ([21-conectores.md](21-conectores.md#transações))  
**Nível:** K  
**Testes:**
  - `connectors/rust/client/src/client/transaction/tests.rs::a_transaction_is_one_call_with_everything_in_it`
  - `connectors/rust/client/src/client/transaction/tests.rs::the_id_is_a_guid_v7_of_now_and_no_two_are_the_same`
  - `connectors/rust/client/src/client/transaction/tests.rs::a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content`
  - `connectors/csharp/Taba.Client.Tests/TransactionTests.cs::a_transaction_is_one_call_with_everything_in_it`
  - `connectors/csharp/Taba.Client.Tests/TransactionTests.cs::the_id_is_a_guid_v7_of_now_and_no_two_are_the_same`
  - `connectors/csharp/Taba.Client.Tests/TransactionTests.cs::a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TransactionTest.java::aTransactionIsOneCallWithEverythingInIt`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TransactionTest.java::theIdIsAGuidV7OfNowAndNoTwoAreTheSame`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TransactionTest.java::aCommitWithNoAnswerIsSentAgainWithTheSameIdAndContent`
  - `connectors/node/test/transaction.test.js::a transaction is one call with everything in it`
  - `connectors/node/test/transaction.test.js::the id of a transaction is a guid v7 of now and no two are the same`
  - `connectors/node/test/transaction.test.js::a commit with no answer is sent again with the same id and content`
  - `connectors/python/tests/test_transaction.py::test_a_transaction_is_one_call_with_everything_in_it`
  - `connectors/python/tests/test_transaction.py::test_the_id_is_a_guid_v7_of_now_and_no_two_are_the_same`
  - `connectors/python/tests/test_transaction.py::test_a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content`
  - `connectors/go/transaction_test.go::TestATransactionIsOneCallWithEverythingInIt`
  - `connectors/go/transaction_test.go::TestTheIDOfATransactionIsAGuidV7OfNowAndNoTwoAreTheSame`
  - `connectors/go/transaction_test.go::TestACommitWithNoAnswerIsSentAgainWithTheSameIDAndContent`
  - `connectors/php/tests/TransactionTest.php::testATransactionIsOneCallWithEverythingInIt`
  - `connectors/php/tests/TransactionTest.php::testTheIdIsAGuidV7OfNowAndNoTwoAreTheSame`
  - `connectors/php/tests/TransactionTest.php::testACommitWithNoAnswerIsSentAgainWithTheSameIdAndContent`
  - `connectors/ruby/test/transaction_test.rb::test_a_transaction_is_one_call_with_everything_in_it`
  - `connectors/ruby/test/transaction_test.rb::test_the_id_is_a_guid_v7_of_now_and_no_two_are_the_same`
  - `connectors/ruby/test/transaction_test.rb::test_a_commit_with_no_answer_is_sent_again_with_the_same_id_and_content`
  - `connectors/ruby/test/transaction_test.rb::test_a_block_commits_at_its_end_and_sends_nothing_when_it_raises`

### UC-CNT-050

**Caso:** Um handler que usa a transação do seu contexto manda nela o ack da mensagem, com o que publicou, numa só chamada; com `delete` desligado as publicações saem sem o ack, um erro não publica nada, um `409` chega a quem chamou, e um handler que não a usa tem o ack de sempre ([21-conectores.md](21-conectores.md#transações))  
**Nível:** K  
**Testes:**
  - `connectors/rust/client/src/client/transaction/tests.rs::a_handler_that_uses_the_transaction_acknowledges_in_it`
  - `connectors/csharp/Taba.Client.Tests/TransactionTests.cs::a_handler_that_uses_the_transaction_acknowledges_in_it`
  - `connectors/java/src/test/java/io/github/rafaelpontani/taba/TransactionTest.java::aHandlerThatUsesTheTransactionAcknowledgesInIt`
  - `connectors/node/test/transaction.test.js::a handler that uses the transaction acknowledges in it`
  - `connectors/python/tests/test_transaction.py::test_a_handler_that_uses_the_transaction_acknowledges_in_it`
  - `connectors/python/tests/test_transaction.py::test_the_asyncio_client_has_the_same_transaction`
  - `connectors/go/transaction_test.go::TestAHandlerThatUsesTheTransactionAcknowledgesInIt`
  - `connectors/php/tests/TransactionTest.php::testAHandlerThatUsesTheTransactionAcknowledgesInIt`
  - `connectors/ruby/test/transaction_test.rb::test_a_handler_that_uses_the_transaction_acknowledges_in_it`

---

## CLI: O `taba-cli`, a linha de comando do cliente

### UC-CLI-001

**Caso:** A conexão vem do perfil; os comandos de API não têm opção de conexão (`--url`, `--token` etc.), só `--profile`, `-o`, `-q` e `--request-id`. A precedência de cada campo é variável `TABA_CLI_*`, perfil e valor embutido. Não existe `ops-url`: a CLI só usa a API do cliente.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/args/tests.rs::reads_values_flags_and_positionals_in_any_order`
  - `connectors/rust/cli/src/args/tests.rs::accepts_equals_attached_short_values_and_a_dash_value`
  - `connectors/rust/cli/src/args/tests.rs::repeated_options_keep_every_value_and_the_last_wins_for_single_reads`
  - `connectors/rust/cli/src/args/tests.rs::double_dash_ends_options_and_a_lone_dash_is_positional`
  - `connectors/rust/cli/tests/commands.rs::without_any_configuration_it_calls_localhost_8080_without_a_token`
  - `connectors/rust/cli/tests/commands.rs::the_default_profile_gives_the_url_and_the_token_from_its_file`

---

### UC-CLI-002

**Caso:** O token vai em `Authorization: Bearer`, vindo do campo `token-file` (primeira linha) ou `token` do perfil, ou de `TABA_CLI_TOKEN`; sem token, a chamada vai sem o cabeçalho. `config show` nunca imprime o token.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/settings/tests.rs::the_token_comes_from_the_highest_level_and_the_file_wins_a_tie`
  - `connectors/rust/cli/tests/commands.rs::without_any_configuration_it_calls_localhost_8080_without_a_token`
  - `connectors/rust/cli/tests/commands.rs::the_default_profile_gives_the_url_and_the_token_from_its_file`
  - `connectors/rust/cli/tests/commands.rs::the_token_variable_works_without_any_profile`

---

### UC-CLI-003

**Caso:** Não existe opção para desligar a verificação do certificado; o campo `ca-file` do perfil acrescenta uma CA a confiar.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::there_is_no_option_to_turn_off_certificate_checks_and_a_missing_ca_file_exits_5`

---

### UC-CLI-004

**Caso:** A saída `json` é a resposta do servidor sem campos acrescentados; `table` e `raw` só mudam a forma. Os `204` não imprimem nada, e `--quiet` não imprime nada em sucesso.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/output/tests.rs::json_is_the_servers_answer_indented_and_raw_is_left_alone`
  - `connectors/rust/cli/src/output/tests.rs::table_lists_the_items_of_a_page_with_a_column_per_field`
  - `connectors/rust/cli/src/output/tests.rs::table_of_one_object_is_field_and_value_and_an_empty_list_says_so`
  - `connectors/rust/cli/src/output/tests.rs::long_cells_are_cut`
  - `connectors/rust/cli/tests/commands.rs::json_is_the_server_answer_indented_table_and_raw_change_only_the_form`
  - `connectors/rust/cli/tests/commands.rs::the_output_format_comes_from_the_profile_and_the_flag_overrides_it`
  - `connectors/rust/cli/tests/commands.rs::a_204_prints_nothing_and_quiet_silences_success`
  - `connectors/rust/cli/tests/commands.rs::a_closed_output_pipe_ends_quietly_like_piping_into_head`
  - `connectors/rust/client/src/json/tests.rs::pretty_reindents_without_touching_scalars`

---

### UC-CLI-005

**Caso:** O erro da API vai para a saída de erro com `código`, mensagem e `requestId` (e o `Retry-After` do `429` e do `503`), e o código de saída é `1`. Uso errado sai com `2`, falha de conexão com `3`, tempo limite com `4` e arquivo ilegível com `5`.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/args/tests.rs::rejects_unknown_options_missing_values_and_values_on_flags`
  - `connectors/rust/cli/src/args/tests.rs::numbers_are_checked_without_calling_the_server`
  - `connectors/rust/cli/src/output/tests.rs::api_errors_print_code_message_request_id_details_and_retry_after`
  - `connectors/rust/cli/src/output/tests.rs::with_json_the_error_response_is_printed_as_it_came`
  - `connectors/rust/cli/tests/commands.rs::there_is_no_option_to_turn_off_certificate_checks_and_a_missing_ca_file_exits_5`
  - `connectors/rust/cli/tests/commands.rs::an_unreadable_token_file_exits_5`
  - `connectors/rust/cli/tests/commands.rs::an_api_error_goes_to_stderr_with_code_message_and_request_id_and_exits_1`
  - `connectors/rust/cli/tests/commands.rs::with_json_the_error_response_is_printed_as_it_came_and_retry_after_gets_its_own_line`
  - `connectors/rust/cli/tests/commands.rs::exit_codes_cover_usage_connection_and_timeout`
  - `connectors/rust/cli/tests/commands.rs::the_request_id_flag_goes_in_the_header`

---

### UC-CLI-006

**Caso:** `topic create` envia só as opções dadas, com `--tag`, `--prefix` repetíveis, e o servidor recusa o que não vale para o tipo.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::topic_create_sends_only_the_options_given`
  - `connectors/rust/cli/tests/commands.rs::topic_create_needs_a_valid_type_and_well_formed_numbers_and_tags`
  - `connectors/rust/cli/tests/commands.rs::the_server_refusal_for_a_field_that_does_not_fit_the_type_is_shown`

---

### UC-CLI-007

**Caso:** `topic list` repassa `name`, `sort`, `limit` e `cursor`; com `--all` percorre todas as páginas pelo `nextCursor` e imprime todos os itens.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::topic_list_passes_name_sort_limit_and_cursor`
  - `connectors/rust/cli/tests/commands.rs::topic_list_all_follows_every_page_and_prints_all_the_items`

---

### UC-CLI-008

**Caso:** `topic get` e `topic update`  
**Então:** o `update` envia só o que foi dado, `default` vira `null` e `--clear-tags` envia o mapa vazio; os campos imutáveis não existem como opção.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::topic_get_and_update_send_only_what_was_given`
  - `connectors/rust/cli/tests/commands.rs::immutable_fields_are_not_options_and_an_empty_update_is_a_usage_error`

---

### UC-CLI-009

**Caso:** `topic delete` e `token revoke` pedem confirmação num terminal e, fora dele, só seguem com `--yes` (sem ele saem com `2`).  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::delete_without_yes_refuses_outside_a_terminal`
  - `connectors/rust/cli/tests/commands.rs::in_a_terminal_delete_asks_and_only_yes_goes_on`
  - `connectors/rust/cli/tests/commands.rs::yes_skips_the_question`

---

### UC-CLI-010

**Caso:** `publish` aceita o corpo pelo argumento, por `--file` (bytes crus) ou por `--stdin`, com `--content-type` (padrão `application/json`), `--json`, `--text`, `--group-id` e `--deduplication-id`. Não valida o corpo, e `--id-only` imprime só o `id`.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::publish_takes_the_body_from_the_argument_the_file_or_stdin`
  - `connectors/rust/cli/tests/commands.rs::publish_wants_exactly_one_body_source_and_one_content_type_choice`
  - `connectors/rust/cli/tests/commands.rs::publish_id_only_and_count`
  - `connectors/rust/cli/tests/commands.rs::publish_does_not_validate_the_body_the_server_does`
  - `connectors/rust/cli/tests/commands.rs::a_distributor_answer_is_printed_whole_even_with_id_only`

---

### UC-CLI-011

**Caso:** `publish` não repete sozinho a chamada depois de `502` ou `504` fora da FIFO; na FIFO a repetição é segura.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::after_a_502_outside_a_fifo_publish_is_not_repeated`
  - `connectors/rust/cli/tests/commands.rs::after_a_502_on_a_fifo_publish_is_repeated_because_the_primary_deduplicates`

---

### UC-CLI-012

**Caso:** `consume` manda só os parâmetros informados (`maxMessages`, `visibilityTimeout`, `waitTime`, `autoCreate` e seus parâmetros) e imprime a mensagem inteira, com o `receiptToken`. `--exit-empty` sai com `6` quando a lista vem vazia, e `--ack` confirma cada mensagem entregue.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::consume_sends_only_the_given_parameters_and_prints_the_whole_message_with_the_receipt`
  - `connectors/rust/cli/tests/commands.rs::the_auto_create_options_need_auto_create`
  - `connectors/rust/cli/tests/commands.rs::consume_raw_prints_only_the_body_one_per_line_and_ack_confirms_each_message`
  - `connectors/rust/cli/tests/commands.rs::exit_empty_returns_6_only_when_nothing_came`
  - `connectors/rust/cli/tests/commands.rs::consume_binary_bodies_come_out_decoded_in_raw_mode`

---

### UC-CLI-013

**Caso:** `subscribe` consome em laço com long polling; com `--exec`, confirma só se o comando sai com `0`, e sem ele imprime e confirma. `--limit` termina após `n` mensagens, e `Ctrl+C` termina sem confirmar a mensagem em andamento.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::subscribe_prints_each_message_confirms_it_and_stops_at_the_limit`
  - `connectors/rust/cli/tests/commands.rs::subscribe_exec_runs_the_command_with_the_body_and_confirms_only_on_exit_zero`
  - `connectors/rust/cli/tests/commands.rs::subscribe_keeps_going_when_the_receipt_went_stale_during_processing`

---

### UC-CLI-014

**Caso:** `ack` e `visibility` exigem `--receipt` (e `--seconds` no segundo); um `receiptToken` obsoleto devolve `message.stale-receipt` (`409`) e o código de saída `1`.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::ack_and_visibility_need_the_receipt_and_visibility_needs_seconds`
  - `connectors/rust/cli/tests/commands.rs::a_stale_receipt_is_a_409_error_with_exit_1`

---

### UC-CLI-015

**Caso:** `token create` envia nome, permissões, prefixos e `expiresAt`, e mostra o segredo uma única vez (`--token-only` imprime só ele); `token list` e `token get` nunca mostram o segredo; `token update` troca `name` e `expiresAt` (`none` remove o prazo). Sem autenticação, o `404 route.not-found` é mostrado como erro.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::token_create_sends_name_permissions_prefixes_and_expiry`
  - `connectors/rust/cli/tests/commands.rs::token_create_validates_the_permissions_without_the_server`
  - `connectors/rust/cli/tests/commands.rs::token_list_get_and_update_use_the_token_routes`
  - `connectors/rust/cli/tests/commands.rs::without_authentication_the_tokens_routes_answer_404_and_the_cli_says_so`

---

### UC-CLI-016

**Caso:** `cluster status` e `node list` usam a API do cliente com o token do perfil; `cluster status` aceita `--scope`, e os comandos `health` não existem porque a CLI nunca chama a API de monitoramento.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/output/tests.rs::the_cluster_status_table_has_one_row_per_node_and_per_condition`
  - `connectors/rust/cli/tests/commands.rs::cluster_status_goes_through_the_client_api_with_the_token`
  - `connectors/rust/cli/tests/commands.rs::cluster_status_validates_the_scope`
  - `connectors/rust/cli/tests/commands.rs::the_cli_has_no_health_commands_because_it_never_calls_the_monitoring_api`

---

### UC-CLI-017

**Caso:** `metrics` (com `--openmetrics` e `--node`), `stats topics`, `stats topic` e `stats groups` vão pela API do cliente (`/metrics`, `/nodes/{id}/metrics`, `/stats/topics*`) e repassam `scope`, `tag`, `condition`, `fields`, `groupBy` e a paginação.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::metrics_prints_the_text_as_it_came_and_openmetrics_changes_the_accept_header`
  - `connectors/rust/cli/tests/commands.rs::stats_pass_scope_tags_condition_fields_group_by_and_pagination`

---

### UC-CLI-018

**Caso:** `drain start`, `drain status` e `drain cancel` agem sobre o nó indicado pela opção obrigatória `--node`, por `/nodes/{id}/drain` da API do cliente, e mostram o `DrainStatus`.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::drain_acts_on_the_node_named_by_the_option_through_the_client_api`
  - `connectors/rust/cli/tests/commands.rs::drain_without_a_node_is_a_usage_error_that_calls_nothing`

---

### UC-CLI-019

**Caso:** `version` mostra a versão do programa e a do contrato; `help <comando>` mostra a ajuda de cada comando.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::version_shows_the_program_and_the_contract_version`
  - `connectors/rust/cli/tests/commands.rs::help_lists_the_commands_and_shows_each_one`

---

### UC-CLI-020

**Caso:** A imagem Docker (Alpine) roda o `taba-cli` como usuário sem privilégios, com o `ENTRYPOINT` no programa, e funciona contra o Compose.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/packaging.rs::the_dockerfile_builds_a_static_binary_and_runs_it_as_an_unprivileged_user_on_alpine`
  - `connectors/rust/cli/tests/packaging.rs::the_docker_script_offers_the_two_linux_platforms`
  - `connectors/rust/cli/tests/packaging.rs::the_compose_file_has_the_init_container_three_nodes_haproxy_and_the_cli_tool`
  - `connectors/rust/cli/tests/packaging.rs::the_haproxy_example_balances_the_client_api_and_passes_the_cluster_port_through_in_tcp`
  - `connectors/rust/cli/tests/packaging.rs::the_node_image_runs_the_taba_binary_without_privileges`

---

### UC-CLI-021

**Caso:** Os scripts `build.sh` e `build.ps1` geram o binário da plataforma, e com `--target` os alvos da tabela de 19b §18.11.8, com `SHA256SUMS`.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/packaging.rs::the_unix_script_covers_the_four_unix_targets_with_checksums_and_a_locked_build`
  - `connectors/rust/cli/tests/packaging.rs::the_windows_script_covers_the_two_windows_targets_with_checksums_and_a_locked_build`
  - `connectors/rust/cli/tests/packaging.rs::the_scripts_do_not_try_to_cross_to_macos_from_another_system`
  - `connectors/rust/cli/tests/packaging.rs::the_windows_binary_does_not_need_the_visual_c_runtime`

---

### UC-CLI-022

**Caso:** Sem arquivo de configuração e sem variável nem perfil, o `taba-cli` usa `http://127.0.0.1:8080` e nenhum token.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/settings/tests.rs::without_file_variables_or_profile_the_built_in_defaults_apply`
  - `connectors/rust/cli/tests/commands.rs::without_any_configuration_it_calls_localhost_8080_without_a_token`

---

### UC-CLI-023

**Caso:** O arquivo de perfis fica na pasta de configuração do usuário (`%APPDATA%\taba\config.yml`, `~/.config/taba/config.yml` ou `~/Library/Application Support/taba/config.yml`); `TABA_CLI_CONFIG` troca o caminho, e em Unix o arquivo nasce com permissão `0600`. `profile path` o imprime.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/profile/tests.rs::the_file_lives_in_the_user_config_folder_of_each_system`
  - `connectors/rust/cli/src/profile/tests.rs::taba_cli_config_overrides_the_path`
  - `connectors/rust/cli/tests/commands.rs::profile_path_prints_the_config_file_location`
  - `connectors/rust/cli/tests/commands.rs::the_default_location_follows_the_system_when_the_override_is_absent`

---

### UC-CLI-024

**Caso:** `profile add` cria um perfil (o primeiro vira o padrão; `--default` torna outro o padrão) e recusa, com `2`, um nome que já existe ou inválido; `profile set` altera e `--unset` apaga campos; `profile remove` pede confirmação ou `--yes`, e remover o padrão deixa o arquivo sem padrão.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/profile/tests.rs::the_first_profile_becomes_the_default_and_names_are_validated`
  - `connectors/rust/cli/src/profile/tests.rs::fields_are_validated_when_set`
  - `connectors/rust/cli/src/profile/tests.rs::a_file_with_the_old_ops_url_field_still_loads_and_drops_it_when_written_again`
  - `connectors/rust/cli/src/profile/tests.rs::removing_the_default_leaves_the_file_without_one`
  - `connectors/rust/cli/tests/commands.rs::profile_add_creates_the_file_the_first_profile_is_the_default_and_a_duplicate_exits_2`
  - `connectors/rust/cli/tests/commands.rs::profile_set_changes_fields_and_unset_clears_them`
  - `connectors/rust/cli/tests/commands.rs::profile_remove_asks_outside_yes_and_removing_the_default_leaves_none`

---

### UC-CLI-025

**Caso:** `profile default` mostra, define ou (com `--none`) remove o padrão; `profile list` marca o padrão e o perfil em uso; `profile show` nunca imprime o token.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/profile/tests.rs::removing_the_default_leaves_the_file_without_one`
  - `connectors/rust/cli/src/profile/tests.rs::set_default_needs_an_existing_profile`
  - `connectors/rust/cli/tests/commands.rs::profile_default_shows_sets_and_clears_and_list_marks_default_and_session`
  - `connectors/rust/cli/tests/commands.rs::profile_show_never_prints_the_token`

---

### UC-CLI-026

**Caso:** O perfil usado é o de `--profile`, senão o de `TABA_CLI_PROFILE`, senão o `default` do arquivo; uma variável `TABA_CLI_*` sobrepõe só o campo que cobre, e perfil inexistente sai com `2`. `config show` diz a origem de cada valor (variável, perfil, padrão).  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/settings/tests.rs::the_profile_is_the_flag_then_the_variable_then_the_file_default`
  - `connectors/rust/cli/src/settings/tests.rs::an_unknown_profile_is_an_error_that_lists_the_known_ones`
  - `connectors/rust/cli/src/settings/tests.rs::a_variable_overrides_only_the_field_it_covers`
  - `connectors/rust/cli/src/settings/tests.rs::an_invalid_variable_value_is_reported_with_its_name`
  - `connectors/rust/cli/tests/commands.rs::the_default_profile_gives_the_url_and_the_token_from_its_file`
  - `connectors/rust/cli/tests/commands.rs::the_profile_flag_beats_the_variable_and_the_variable_overrides_only_its_field`
  - `connectors/rust/cli/tests/commands.rs::an_unknown_profile_is_a_usage_error`
  - `connectors/rust/cli/tests/commands.rs::config_show_tells_where_each_value_came_from`

---

### UC-CLI-027

**Caso:** `profile session` não grava nada em disco  
**Então:** imprime as linhas para o terminal aplicar (`TABA_CLI_PROFILE` com um nome; as variáveis `TABA_CLI_*` com campos, que formam o perfil temporário; o desfazer com `--clear`), na sintaxe de `--shell sh`, `powershell` ou `cmd`, com os valores escapados.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/commands/profile/tests.rs::session_lines_for_a_saved_profile_and_for_loose_fields`
  - `connectors/rust/cli/src/commands/profile/tests.rs::clearing_unsets_the_profile_and_every_field_variable`
  - `connectors/rust/cli/src/commands/profile/tests.rs::values_are_escaped_for_the_chosen_shell`
  - `connectors/rust/cli/src/commands/profile/tests.rs::shell_names_are_checked`
  - `connectors/rust/cli/tests/commands.rs::profile_session_prints_lines_and_writes_nothing`
  - `connectors/rust/cli/tests/commands.rs::profile_session_defaults_to_powershell_on_windows_and_checks_its_arguments`

---

### UC-CLI-028

**Caso:** O arquivo de perfis é lido e reescrito por inteiro de forma atômica (arquivo temporário e renomeação); YAML inválido ou arquivo ilegível sai com `5` e a linha do erro, e uma gravação interrompida não deixa o arquivo pela metade.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/profile/tests.rs::the_file_round_trips_in_order`
  - `connectors/rust/cli/src/profile/tests.rs::invalid_content_is_refused_with_a_reason`
  - `connectors/rust/cli/src/profile/tests.rs::a_missing_file_is_empty_and_saving_replaces_it_atomically`
  - `connectors/rust/cli/src/profile/tests.rs::the_saved_file_is_private_on_unix`
  - `connectors/rust/cli/src/yaml/tests.rs::reads_the_documented_example`
  - `connectors/rust/cli/src/yaml/tests.rs::handles_comments_blank_lines_bom_and_empty_documents`
  - `connectors/rust/cli/src/yaml/tests.rs::reads_quoted_scalars_and_keeps_hash_inside_quotes`
  - `connectors/rust/cli/src/yaml/tests.rs::reports_the_line_of_invalid_yaml`
  - `connectors/rust/cli/src/yaml/tests.rs::rendering_then_parsing_gives_the_same_values_for_awkward_text`
  - `connectors/rust/cli/src/yaml/tests.rs::renders_nested_maps_and_empty_maps`
  - `connectors/rust/cli/tests/commands.rs::an_invalid_config_file_exits_5_with_the_line`
  - `connectors/rust/cli/tests/commands.rs::a_hand_written_config_with_comments_and_quotes_is_read`

---

### UC-CLI-029

**Caso:** `taba-cli profile` sem subcomando, num terminal, abre a tela interativa  
**Então:** a lista de perfis navegada com `↑`/`↓`, com o padrão marcado (`●`) e o perfil em uso na sessão; `Enter` abre o formulário, `n` cria, `d` define o padrão, `q`/`Esc` saem.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/form/tests.rs::a_short_terminal_scrolls_to_keep_the_focused_line_visible`
  - `connectors/rust/cli/src/tui/screen/tests.rs::the_list_shows_profiles_with_the_default_and_the_session_profile_and_never_the_token`
  - `connectors/rust/cli/src/tui/screen/tests.rs::up_and_down_move_the_selection_and_stay_inside_the_list`
  - `connectors/rust/cli/src/tui/screen/tests.rs::an_empty_list_says_so_and_offers_n`
  - `connectors/rust/cli/src/tui/screen/tests.rs::q_escape_and_ctrl_c_leave_the_screen`
  - `connectors/rust/cli/src/tui/screen/tests.rs::d_makes_the_selected_profile_the_default_and_saves`
  - `connectors/rust/cli/tests/commands.rs::the_interactive_screen_creates_a_profile_that_the_commands_then_use`
  - `connectors/rust/cli/tests/commands.rs::the_interactive_screen_removes_after_confirming_and_marks_the_default`

---

### UC-CLI-030

**Caso:** O formulário de perfil é navegado com `↑`/`↓`/`Tab`; campos de texto se editam direto, `output` é escolha (`←`/`→`) e `Perfil padrão` é caixa (`Espaço`); campo vazio mostra o valor que valerá e apagar o texto equivale a `--unset`; `Ctrl+S` ou o botão Salvar grava o mesmo que `profile add`/`set`.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/form/tests.rs::arrows_and_tab_move_between_fields_and_buttons_wrapping_around`
  - `connectors/rust/cli/src/tui/form/tests.rs::text_fields_are_edited_in_place_with_the_cursor_keys`
  - `connectors/rust/cli/src/tui/form/tests.rs::editing_handles_multibyte_characters`
  - `connectors/rust/cli/src/tui/form/tests.rs::output_is_a_choice_and_the_default_is_a_box`
  - `connectors/rust/cli/src/tui/form/tests.rs::empty_fields_show_the_value_that_will_apply`
  - `connectors/rust/cli/src/tui/form/tests.rs::an_empty_field_is_left_out_of_the_profile_like_unset`
  - `connectors/rust/cli/src/tui/form/tests.rs::ctrl_s_and_the_buttons_ask_to_save_test_and_cancel`
  - `connectors/rust/cli/src/tui/form/tests.rs::the_cursor_sits_after_the_typed_text_of_the_focused_field`
  - `connectors/rust/cli/src/tui/keys/tests.rs::decodes_arrows_in_csi_and_application_mode`
  - `connectors/rust/cli/src/tui/keys/tests.rs::decodes_editing_keys`
  - `connectors/rust/cli/src/tui/keys/tests.rs::a_lone_escape_is_the_escape_key_and_control_letters_are_named`
  - `connectors/rust/cli/src/tui/keys/tests.rs::decodes_typed_text_including_multibyte_and_pasted_runs`
  - `connectors/rust/cli/src/tui/keys/tests.rs::unknown_sequences_are_skipped_whole`
  - `connectors/rust/cli/src/tui/screen/tests.rs::a_new_profile_is_created_through_the_form_and_the_first_one_becomes_the_default`
  - `connectors/rust/cli/src/tui/screen/tests.rs::a_second_profile_does_not_take_the_default_unless_the_box_is_ticked`
  - `connectors/rust/cli/src/tui/screen/tests.rs::editing_an_existing_profile_changes_it_in_place_and_a_rename_keeps_the_default`
  - `connectors/rust/cli/src/tui/screen/tests.rs::unticking_the_box_of_the_default_profile_removes_the_default`
  - `connectors/rust/cli/tests/commands.rs::the_interactive_screen_creates_a_profile_that_the_commands_then_use`

---

### UC-CLI-031

**Caso:** O formulário valida na hora (URL, números, nome repetido ou com caracteres inválidos)  
**Então:** o erro aparece em vermelho sob o campo e Salvar não grava enquanto houver erro.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/form/tests.rs::invalid_values_get_a_message_under_the_field`
  - `connectors/rust/cli/src/tui/form/tests.rs::the_name_is_required_and_checked_but_an_edited_profile_may_keep_its_own_name`
  - `connectors/rust/cli/src/tui/screen/tests.rs::save_is_refused_while_a_field_is_invalid`

---

### UC-CLI-032

**Caso:** O botão Testar conexão faz `GET /topics?limit=1` com os valores ainda não salvos do formulário e mostra o resultado numa linha; só informa e não impede de salvar.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/screen/tests.rs::test_connection_uses_the_unsaved_values_and_only_reports`
  - `connectors/rust/cli/src/tui/screen/tests.rs::testing_is_refused_while_the_form_has_errors`
  - `connectors/rust/cli/src/tui/tests.rs::the_connection_config_uses_builtin_values_where_the_profile_is_silent`
  - `connectors/rust/cli/src/tui/tests.rs::an_unreadable_token_file_or_ca_file_is_reported`
  - `connectors/rust/cli/tests/commands.rs::the_interactive_test_button_calls_the_client_api_with_the_unsaved_values`

---

### UC-CLI-033

**Caso:** Remover (`Del` ou `r`) pede a confirmação `[s/N]` antes de apagar; `Esc` num formulário alterado pede confirmação; `Ctrl+C` em qualquer tela sai e restaura o terminal; o que foi confirmado já está gravado e o formulário não salvo é descartado.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/form/tests.rs::escape_cancels_at_once_when_nothing_changed_and_asks_when_it_did`
  - `connectors/rust/cli/src/tui/form/tests.rs::ctrl_c_quits_from_anywhere`
  - `connectors/rust/cli/src/tui/keys/tests.rs::a_lone_escape_is_the_escape_key_and_control_letters_are_named`
  - `connectors/rust/cli/src/tui/screen/tests.rs::removing_asks_first_and_only_s_removes`
  - `connectors/rust/cli/src/tui/screen/tests.rs::removing_the_default_leaves_the_file_without_one`
  - `connectors/rust/cli/src/tui/screen/tests.rs::an_unsaved_form_is_discarded_on_a_second_escape`
  - `connectors/rust/cli/src/tui/screen/tests.rs::ctrl_c_quits_from_the_form_too`
  - `connectors/rust/cli/src/tui/screen/tests.rs::a_failed_write_keeps_the_previous_state_and_shows_the_error`
  - `connectors/rust/cli/tests/commands.rs::the_interactive_screen_removes_after_confirming_and_marks_the_default`

---

### UC-CLI-034

**Caso:** `token` e `token-file` são mostrados e editados à vista no formulário (o token no `config.yml` não é criptografado); `profile show` e `config show` continuam sem mostrar o token.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/form/tests.rs::the_token_is_shown_in_plain_text`

---

### UC-CLI-035

**Caso:** A tela usa tela alternada, ANSI e entrada em modo cru (`stty` no Linux e macOS, `SetConsoleMode` no Windows) e restaura o terminal ao sair; `NO_COLOR` tira as cores; um terminal menor que 60x16 mostra um aviso, e a tela se redesenha ao mudar de tamanho.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/screen/tests.rs::a_terminal_smaller_than_60_by_16_shows_a_warning_instead_of_a_broken_screen`
  - `connectors/rust/cli/src/tui/screen/tests.rs::colors_are_only_emitted_when_asked_for`

---

### UC-CLI-036

**Caso:** Fora de um terminal (entrada ou saída redirecionada), `taba-cli profile` sem subcomando não abre a tela  
**Então:** imprime a ajuda dos comandos de perfil e sai com `2`.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::outside_a_terminal_the_profile_command_prints_help_and_exits_2`

---

### UC-CLI-037

**Caso:** `topic create <nome> --or-update` declara o tópico com `PUT /topics/{topic}` (corpo sem `name`), com `--recreate if-empty|always`  
**Então:** imprime o tópico como o `create` e o desfecho (`created`, `updated`, `recreated`) na saída de erro (nada com `-q`); `--recreate` sem `--or-update` ou com outro valor é erro de uso (`2`) sem nada enviado; `--recreate always` pede confirmação (fora de um terminal só com `--yes`); `409 topic.immutable-mismatch` é mostrado com o código.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::topic_create_or_update_puts_the_body_without_the_name_and_says_the_outcome`
  - `connectors/rust/cli/tests/commands.rs::topic_create_or_update_checks_recreate_and_asks_before_always`

---

### UC-CLI-038

**Caso:** `topic delete <nome> --if-empty`  
**Então:** envia `DELETE /topics/{topic}?ifEmpty=true`; uma fila com mensagens é `409 topic.not-empty` (saída `1`); a confirmação continua sendo pedida (fora de um terminal só com `--yes`).  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::topic_delete_if_empty_sends_if_empty_and_a_queue_with_messages_is_an_error`

---

### UC-CLI-039

**Caso:** `topic create --type stream --partitions N` e `message publish` em um stream  
**Então:** cria o stream com suas partições e `--max-bytes`; `--partitions` e `--max-bytes` em outro tipo, e as opções de fila em um stream, são erro de uso (saída `2`); `publish --partition P --header k=v --acks leader` os envia na query do registro  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::topic_create_makes_a_stream_with_partitions_and_refuses_options_of_another_type`
  - `connectors/rust/cli/tests/commands.rs::publish_sends_the_partition_headers_and_acks_of_a_stream_record`

---

### UC-CLI-040

**Caso:** `message consume` de um stream, `topic partitions` e `topic reset-offsets`  
**Então:** `--partition` com `--offset` ou `--from` lê uma partição; `--consumer-group` e `--consumer-id` leem como membro (com `--auto-offset-reset` e `--auto-commit`), e `--ack` confirma o último registro de cada partição; `topic partitions` mostra donos, offsets e o atraso de cada grupo; `topic reset-offsets --consumer-group g --to earliest|latest|<instante>` ou `--offset p=o` chama `PUT /topics/{topic}/offsets`  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::consume_reads_a_partition_or_a_group_and_ack_commits_the_last_of_each_partition`
  - `connectors/rust/cli/tests/commands.rs::topic_partitions_and_reset_offsets_call_the_stream_routes`

---

### UC-CLI-041

**Caso:** A aba Tópicos da tela recebe um stream de `GET /topics`  
**Então:** a lista o rotula `stream` e o resumo mostra `(stream, N partições)` e os limites mensagem · ttl · partição; o polling não o amostra como fila; editá-lo trava o tempo ocioso e o máximo de entregas e deixa o ttl e os bytes editáveis.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::a_stream_is_recognized_with_its_partitions_and_its_limits`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::a_stream_has_no_queue_charts_and_is_not_received_like_a_queue`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::editing_a_stream_locks_what_only_a_queue_has`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_stream_in_the_list_shows_its_partitions_and_limits`

---

### UC-CLI-042

**Caso:** Criar e editar um stream no formulário de tópico da tela  
**Então:** o tipo é uma opção entre três (`queue`, `stream`, `distributor`) girada com as setas ou o espaço; trocá-lo trava e esvazia os campos dos outros tipos; um stream vai com `type: "stream"`, `partitions` (1 a 1000) e os bytes por partição; ao editar, as partições só crescem (um número menor é recusado antes do envio) e `default` envia `maxBytes: null`.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/editor/tests.rs::a_choice_turns_with_the_arrows_and_the_space_and_takes_no_text`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::creating_a_stream_chooses_its_type_and_sends_its_partitions`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::changing_the_type_locks_and_empties_what_does_not_apply`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::the_partitions_of_a_new_stream_go_from_1_to_1000`
  - `connectors/rust/cli/src/tui/screens/topics/tests.rs::the_partitions_of_a_stream_only_grow_and_its_size_goes_back_to_the_default`

---

### UC-CLI-043

**Caso:** Publicar um registro num stream pela tela de Mensagens  
**Então:** o formulário tem a chave, a partição e os cabeçalhos (um `nome=valor` por linha); eles vão na query de `POST /topics/{topic}/messages`, e nenhum vai quando vazio; um nome de cabeçalho vazio, reservado (`taba.`) ou repetido, ou uma partição fora da faixa, é recusado no formulário, que diz a linha e põe o cursor nela; a resposta mostra a partição e o offset.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::publishing_to_a_stream_sends_the_key_the_partition_and_the_headers`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::a_record_with_no_key_partition_or_headers_sends_none`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::the_headers_and_the_partition_are_checked_in_the_form_and_point_at_the_wrong_line`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::parse_headers_follows_the_rules_of_the_server`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_publish_form_of_a_stream_and_a_read_of_a_partition`

---

### UC-CLI-044

**Caso:** Ir a um offset de uma partição de um stream pela tela de Mensagens (`/`)  
**Então:** o formulário pede a partição, o início (`earliest`, `latest` ou um offset) e quantos (1 a 1000) e chama `GET /topics/{topic}/messages?partition=` com `from` ou `offset`; a tabela mostra a posição, a chave, os cabeçalhos e o estado `guardado`; a leitura seguinte é oferecida a partir do `nextOffset`; confirmar, devolver e esvaziar são recusados com o motivo.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::reading_a_stream_takes_a_partition_from_an_offset_and_goes_on_from_where_it_ended`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::the_read_form_of_a_stream_checks_the_partition_the_start_and_the_number`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_publish_form_of_a_stream_and_a_read_of_a_partition`

---

### UC-CLI-045

**Caso:** A tela de Partições de um stream (`t` ou o menu)  
**Então:** lê `GET /topics/{topic}/partitions` a cada intervalo e mostra, por partição, o primário, as réplicas, o início, o fim e os registros, e por grupo de consumidores o atraso total e o atraso da partição sob o cursor; uma partição cujo primário não respondeu é marcada e o resto é mantido; numa fila ou num distribuidor a tecla é recusada, e o menu de um stream tem Partições e nada a esvaziar.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::t_opens_the_partitions_of_a_stream_and_reads_them_every_interval`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::the_arrows_choose_a_partition_and_stay_inside_a_reading_that_shrank`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::a_partition_whose_primary_did_not_answer_is_marked_and_the_rest_is_kept`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::only_a_stream_has_partitions`
  - `connectors/rust/cli/src/tui/menu/tests.rs::the_menu_of_a_stream_opens_its_partitions_and_has_nothing_to_empty`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_partitions_of_a_stream_and_the_lag_of_its_groups`

---

### UC-CLI-046

**Caso:** Os gráficos de um stream (`g` num stream)  
**Então:** três gráficos alimentados pela leitura de `/partitions`, nunca pelas estatísticas de `GET /topics/{topic}`: o atraso dos grupos (o maior e até três grupos seguidos), o fluxo por segundo (entre duas leituras, os registros gravados e os que cada grupo seguido processou; um offset que recuou conta 0) e o fim de cada partição; uma partição que não respondeu deixa um buraco e marca o ponto como incompleto; as setas escolhem o gráfico e `e` exporta o CSV.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::g_opens_the_charts_of_a_stream_fed_by_its_partitions`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::a_partition_that_did_not_answer_leaves_a_gap_and_the_reading_is_partial`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::the_charts_of_a_stream_are_chosen_with_the_arrows_and_exported`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_charts_of_a_stream_lag_growth_and_ends`

---

### UC-CLI-047

**Caso:** Navegar pelos registros de um stream na sua tela de Mensagens (`x`, o menu, ou `Enter` numa partição)  
**Então:** as partições ficam listadas à esquerda e `←` `→` escolhem uma; os seus últimos 100 registros são lidos com o fim dado por `/partitions` e mostrados do mais novo ao mais antigo; descer perto do fim da lista lê a página mais antiga, até o primeiro registro guardado, uma página por vez; `Home` e `End` vão aos mais novos e aos mais antigos; a tela abre parada, e `Espaço` acompanha os mais novos: ao vivo, cada leitura das partições que mostra um fim maior traz para o topo os registros gravados (na primeira linha o cursor acompanha o mais novo; mais abaixo, fica no seu registro); `Espaço` de novo para; `r` lê a partição de novo a partir dos mais novos sem formulário, e `/` abre o formulário para ir a um offset (recusado numa fila); uma página que falha vira uma linha e as linhas ficam.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::a_stream_opens_on_the_newest_records_of_a_partition_newest_first_and_does_not_follow_them`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::going_down_reads_the_older_records_until_the_first_the_partition_keeps`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::live_the_appended_records_come_in_on_top_and_space_pauses_and_resumes`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::enter_on_a_partition_reads_its_records`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::end_reads_the_oldest_records_and_a_page_that_failed_is_told`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::r_in_a_stream_reads_the_partition_again_from_the_newest_and_slash_goes_to_an_offset`
  - `connectors/rust/cli/src/tui/menu/tests.rs::read_messages_in_the_menu_of_a_stream_opens_its_records_without_a_form`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_publish_form_of_a_stream_and_a_read_of_a_partition`

---

### UC-CLI-050

**Caso:** A aba **Gateways** da tela lista uma linha por nó e protocolo (SQS, SNS, AMQP, Kafka), com o estado, a porta, as conexões abertas, as requisições e os erros, lidos de `GET /nodes/{nodeId}/gateways`; o cursor anda pelas linhas e para na primeira e na última.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::the_table_is_one_row_per_node_and_protocol`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::the_selection_moves_over_the_rows_and_stops_at_the_ends`

---

### UC-CLI-051

**Caso:** Um gateway **desligado** (`gateway.<protocol>.enabled` falso) aparece como desligado, sem porta e com zeros, e **não** é uma leitura falha: o nó continua na tabela e a leitura não tem erro.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_gateway_that_is_off_is_not_a_failed_read`

---

### UC-CLI-052

**Caso:** `Enter` numa linha abre os números completos daquele protocolo naquele nó (conexões abertas, aceitas, fechadas e recusadas, requisições e erros), que a tabela não tem largura para mostrar; `Esc` fecha. Uma linha de nó sem leitura não abre nada.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::enter_opens_the_numbers_of_the_selected_protocol`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_row_with_nothing_to_show_opens_no_popup`
  - `connectors/rust/cli/src/tui/screens/gateways/view/tests.rs::the_popup_says_off_when_the_gateway_is_off`
  - `connectors/rust/cli/src/tui/screens/gateways/view/tests.rs::the_popup_says_the_same_thing_in_portuguese`

---

### UC-CLI-053

**Caso:** Um nó que não responde **não é lido** e fica marcado sob a tabela, sem impedir a leitura dos outros; uma leitura que falha depois de já ter respondido mantém os últimos números, marcados como antigos.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_node_that_is_out_is_not_read_and_does_not_hold_the_table`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_read_that_fails_is_named_under_the_table`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_read_that_fails_after_answering_keeps_the_last_numbers`

---

### UC-CLI-054

**Caso:** O `g` numa linha abre os **gráficos do fluxo** do nó dono daquela linha — as conexões abertas, as requisições e os erros por segundo, uma linha por protocolo daquele nó —, amostrados das leituras da aba no intervalo do histórico, com as taxas vindas de duas leituras seguidas e um buraco onde um contador diminuiu; o `Esc` volta para a tabela, uma linha de nó sem leitura diz no rodapé que não há o que desenhar, e a movimentação, a janela, o congelamento, a escala e a tela cheia são os de todo gráfico.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::g_opens_the_charts_of_the_node_the_row_belongs_to`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_row_without_a_gateway_reading_has_nothing_to_chart`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::the_charts_sample_the_connections_and_both_rates`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::a_counter_that_goes_down_leaves_a_gap_not_a_negative_rate`
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::the_charts_move_between_the_indicators_and_the_full_screen`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_gateway_charts_in_both_sizes_and_languages`

---

### UC-CLI-055

**Caso:** O `e` nos gráficos dos gateways abre o diálogo de exportação e grava as linhas visíveis do gráfico em tela em CSV — a hora em UTC e uma coluna por protocolo — no arquivo que a pessoa nomear.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/gateways/tests.rs::the_chart_on_screen_is_written_to_a_file`

---

### UC-CLI-056

**Caso:** A hora de um registro de um stream e um grupo de consumidores mostrado como referência (`c`)  
**Então:** cada registro mostra a hora em que foi publicado (`publishedAt`), não a hora em que foi lido; `c` pega os grupos da última leitura de `/partitions` um após o outro por nome e depois nenhum, sem pedir nada; com um grupo, a linha acima da tabela diz o offset confirmado e o atraso dele na partição, a lista de partições o atraso em cada uma, e cada registro fica `pendente` (offset ≥ confirmado) ou `processado`; uma partição onde o grupo não tem offset diz isso; numa fila a tecla é recusada com o motivo.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::a_record_shows_when_it_was_published_and_a_group_marks_what_it_has_not_processed`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_stream_with_a_group_of_reference_a_search_and_the_move_of_the_group`

---

### UC-CLI-057

**Caso:** Filtrar os registros de um stream por um texto, ou buscá-lo nas mensagens lidas (`f`, `n`)  
**Então:** `f` pede um texto, procurado sem diferenciar maiúsculas na chave, nos cabeçalhos, no corpo, no id e na posição. Num stream as linhas passam a ser só os registros que o têm, a tela deixa de seguir o fim e as páginas mais antigas são lidas até haver 50 linhas abaixo do cursor (até 1000 registros por rodada, `n` lê mais para trás); a linha de estado diz quantos foram achados em quantos lidos; outro texto recomeça nos registros mais novos, `←` `→` levam o filtro para a outra partição e `Esc`, `Espaço` ou um texto vazio o encerram (todos os registros, ao vivo; o `Esc` seguinte fecha a tela). Numa fila vai à próxima linha com o texto e `n` à seguinte, sem filtrar; um texto vazio encerra a busca e o `n` então diz que não há nenhuma.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::f_filters_a_stream_to_the_records_with_the_text_and_reads_the_older_ones`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::f_in_a_queue_goes_to_the_next_row_with_the_text`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_stream_with_a_group_of_reference_a_search_and_the_move_of_the_group`

---

### UC-CLI-058

**Caso:** Ir à partição de uma chave ou a um momento de um stream (`/`)  
**Então:** o formulário tem uma chave, que escolhe a partição com o murmur2 como o servidor faz (acima da partição digitada), e **a partir de** aceita um momento (um instante RFC 3339, uma data, uma hora de hoje em UTC ou um tempo atrás: `15m`, `2h`, `1d`), mandado como `from=<instante>`; o cursor vai ao registro mais novo da chave, ou ao registro onde a leitura começou.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::slash_goes_to_the_partition_of_a_key_and_to_a_moment`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::a_moment_is_an_instant_a_date_a_time_of_today_or_a_time_ago`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::the_read_form_of_a_stream_checks_the_partition_the_start_and_the_number`

---

### UC-CLI-059

**Caso:** Mover um grupo de consumidores de um stream pela tela de Mensagens (`R`)  
**Então:** o formulário oferece o grupo de referência e o offset sob o cursor; `earliest`, `latest` e um momento movem o grupo em todas as partições, um offset só na partição que está sendo navegada; um destino errado ou um grupo vazio são recusados no formulário; nada é mandado até o nome do grupo ser digitado na confirmação; então vai `PUT /topics/{topic}/offsets` com `consumerGroup` e `to` ou `offsets`, a linha de resultado diz onde o grupo ficou em cada partição e as partições são lidas de novo; sem `manage`, e numa fila, a tecla é recusada com o motivo.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::r_moves_a_group_after_its_name_is_typed`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_stream_with_a_group_of_reference_a_search_and_the_move_of_the_group`

### UC-CLI-060

**Caso:** `transaction commit` manda os acks, devoluções, dead-letters e publicações das suas opções numa só chamada e imprime a resposta; uma opção em outra forma, ou nenhuma opção, não manda nada; com resultado desconhecido, a mensagem diz como perguntar com `transaction get <id>` ([20-cli.md](20-cli.md))  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/commands.rs::a_transaction_is_one_call_with_the_acks_and_the_publications`
  - `connectors/rust/cli/tests/commands.rs::a_wrong_transaction_is_not_sent_and_one_with_no_known_outcome_says_how_to_ask`

### UC-CLI-061

**Caso:** `T` na TUI, em qualquer aba, começa uma transação ([20b](20b-cli-ui.md#transações))  
**Então:** nada é chamado: ela é montada em memória; a caixa diz o que é uma transação e os passos; uma vazia não é confirmada; `Esc` a mantém aberta e `d` a descarta, perguntando antes quando ela tem algo; um token sem `publish` nem `consume` é recusado com o motivo; outro perfil começa sem ela.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::t_begins_a_transaction_on_any_tab_and_nothing_is_sent`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::a_transaction_with_something_asks_before_it_is_thrown_away`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::a_token_that_neither_publishes_nor_consumes_cannot_begin_one`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::another_profile_starts_without_the_transaction`

### UC-CLI-062

**Caso:** As teclas das mensagens com uma transação aberta: `a`, `v`, `D` e `A`  
**Então:** nada é enviado: a mensagem entra na transação para receber ack, ser devolvida ou ir para a dead-letter; outra tecla troca a primeira, a mesma tira; `A` pega as que ainda não foram decididas; uma leitura retém por 120 s. Sem transação aberta as teclas fazem o que sempre fizeram, e `D` diz como começar uma.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::the_keys_of_the_messages_wait_in_the_transaction_and_the_same_key_takes_out`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::without_a_transaction_the_keys_do_what_they_always_did`

### UC-CLI-063

**Caso:** Publicar com uma transação aberta  
**Então:** o formulário tem a caixa marcada "Na transação": enviado, a mensagem espera na transação e ninguém a vê; com a caixa desmarcada ela é publicada na hora.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::a_publication_waits_in_the_transaction_unless_its_box_is_cleared`

### UC-CLI-064

**Caso:** Confirmar a transação aberta (`T`, `Enter`)  
**Então:** um `POST /transactions` com um `id` feito aqui (GUID v7) e todos os itens; nada dela muda enquanto está a caminho; confirmada, as mensagens da tela mostram o que houve com elas e uma caixa diz para onde foi cada publicação, sem tirar o que a pessoa abriu nesse meio-tempo.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::the_commit_is_one_call_and_then_the_messages_are_settled_and_its_result_is_shown`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::an_answer_does_not_take_away_what_was_opened_meanwhile`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::a_new_id_is_a_guid_v7_of_the_moment`

### UC-CLI-065

**Caso:** O envio é `409 transaction.aborted`, ou é recusado  
**Então:** a transação continua aberta com tudo o que tinha, o item que o servidor nomeia fica marcado e sob o cursor, e o próximo envio tem outro `id`; uma abortada fica na lista da sessão, uma recusada não.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::an_aborted_one_stays_open_with_the_item_marked_to_be_fixed_and_sent_as_another`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::a_refused_one_was_never_a_transaction`

### UC-CLI-066

**Caso:** O envio fica sem resposta (ou recebe `5xx`), ou recebe `202`  
**Então:** sem resposta nada dela pode mudar, e `Enter` a repete com o mesmo `id` até uma resposta decidir, mesmo que um erro venha no meio; com `202` ela é consultada uma vez por segundo até acabar.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::with_no_answer_only_the_same_id_is_repeated_until_it_is_decided`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::one_still_being_applied_is_asked_about_until_it_ends`

### UC-CLI-067

**Caso:** `e` na revisão da transação  
**Então:** cada mensagem dela é retida por mais 120 s, uma chamada por mensagem; a que não pôde ser estendida aparece como acabada.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::e_holds_every_message_of_the_transaction_for_longer`

### UC-CLI-068

**Caso:** A aba Transações (`6`)  
**Então:** com `admin`, os totais e as taxas de todos os nós e as últimas transações do cluster, o que está em andamento primeiro, lidos só com a aba aberta; `Enter` abre uma, `f` abre uma pelo `id`; sem `admin`, só as desta sessão.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::the_tab_lists_the_transactions_of_the_cluster_and_opens_one`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::f_opens_one_by_its_id`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::without_admin_the_tab_has_the_ones_of_this_session`

### UC-CLI-069

**Caso:** Como as transações são desenhadas  
**Então:** uma linha sob as abas, em todas elas, enquanto houver uma aberta; a caixa com os passos, a revisão, a retenção que acabou, o envio sem resposta, a abortada e a confirmada; a aba com e sem `admin`; nos dois idiomas e tamanhos.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/view/tests.rs::a_transaction_being_put_together_its_review_and_its_end`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_transactions_tab_in_both_sizes_and_languages`

### UC-CLI-070

**Caso:** A TUI mostra qualquer condição do cluster ([20b](20b-cli-ui.md#cluster))  
**Então:** cada uma das doze condições que o servidor informa tem, nos dois idiomas, o seu nome, o que significa e o que fazer.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/i18n/tests.rs::every_condition_of_the_server_has_its_name_meaning_and_what_to_do`

### UC-CLI-071

**Caso:** O cursor está num stream na lista da aba Tópicos ([20b](20b-cli-ui.md#gráficos-de-um-stream))  
**Então:** a faixa sob a lista mostra o atraso, o fluxo e os fins, lidos de `/partitions` e nunca das estatísticas de fila; `g` continua do que foi amostrado; um nome criado de novo com outro tipo recomeça; na faixa só aparecem os valores que cabem inteiros.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::the_strip_under_the_list_shows_the_charts_of_a_stream_and_g_goes_on_from_them`
  - `connectors/rust/cli/src/tui/screens/topics/monitor/tests.rs::a_name_created_again_as_another_type_starts_its_strip_over`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_strip_of_a_stream_has_its_lag_its_flow_and_its_ends`

### UC-CLI-072

**Caso:** `Enter` numa transação da aba Transações ([20b](20b-cli-ui.md#a-aba))  
**Então:** as mensagens recebidas com o que foi feito com cada uma, os grupos movidos e as publicações são listados, e o item que a abortou fica marcado; as setas os percorrem; os corpos só aparecem nas desta sessão.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::an_opened_transaction_shows_its_items_and_marks_the_one_that_aborted_it`
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::one_of_this_session_also_shows_what_its_messages_say`

### UC-CLI-073

**Caso:** A aba Transações, ou as mensagens de um stream, é aberta com o cluster em movimento  
**Então:** o que aparece é aquele momento e fica parado; `r` lê de novo uma vez, `Espaço` acompanha ao vivo e `Espaço` de novo para; voltar à aba mostra as daquele momento.  
**Nível:** U  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/transactions/tests.rs::the_list_stays_as_it_was_opened_until_live_is_asked_for`
  - `connectors/rust/cli/src/tui/screens/topics/messages/tests.rs::a_stream_opens_on_the_newest_records_of_a_partition_newest_first_and_does_not_follow_them`

---

### UC-CLI-074

**Caso:** `subscribe --exec` com aspas no comando, em todo sistema  
**Então:** o interpretador do sistema (`sh`; `cmd` no Windows) recebe o comando como foi digitado, e o código de saída volta.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/system.rs::exec_gives_the_command_to_the_shell_with_its_quotes_as_they_were_typed`
  - `connectors/rust/cli/tests/system.rs::exec_returns_the_exit_code_of_the_command`

### UC-CLI-075

**Caso:** `taba-cli upgrade` ([20](20-cli.md#instalar-e-atualizar))  
**Então:** o programa é trocado pelo binário da última versão final, ou da versão dada, para o seu sistema e arquitetura; `--check` só diz se há uma mais nova, e nada é baixado quando está em dia.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/upgrade.rs::it_replaces_the_program_with_the_latest_release_of_each_system`
  - `connectors/rust/cli/tests/upgrade.rs::check_only_says_that_there_is_a_newer_one`
  - `connectors/rust/cli/tests/upgrade.rs::nothing_is_downloaded_when_it_is_up_to_date_or_newer`
  - `connectors/rust/cli/tests/upgrade.rs::a_version_can_be_chosen_and_must_exist`
  - `connectors/rust/cli/src/commands/upgrade/tests.rs::versions_compare_as_the_releases_do`
  - `connectors/rust/cli/src/commands/upgrade/tests.rs::each_system_gets_its_own_file`
  - `connectors/rust/cli/src/commands/upgrade/tests.rs::the_checksum_is_the_one_of_the_exact_name`
  - `connectors/rust/cli/tests/packaging.rs::the_release_has_the_files_that_upgrade_and_the_installers_ask_for`

### UC-CLI-076

**Caso:** `upgrade` com SHA256 errado, um binário que não executa, uma versão sem binário para o sistema, um redirecionamento que não é HTTPS ou sem rede  
**Então:** termina com um erro que diz por quê, e o programa atual fica como estava, sem nada deixado na pasta.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/upgrade.rs::a_binary_that_is_not_the_published_one_or_does_not_run_changes_nothing`
  - `connectors/rust/cli/tests/upgrade.rs::a_release_without_this_system_no_network_and_a_plain_http_redirect_are_errors`

### UC-CLI-077

**Caso:** `upgrade` de um programa instalado por um pacote do sistema, pelo cargo ou pelo Docker  
**Então:** o `.deb`, `.rpm` ou `.msi` da versão é conferido e instalado pelo sistema, nunca o binário solto; para o cargo e o Docker não muda nada, diz como atualizá-lo por lá e sai com `2`, e `--check` ainda responde.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/upgrade.rs::a_program_from_a_system_package_is_updated_by_the_package_of_the_release`
  - `connectors/rust/cli/tests/upgrade.rs::a_program_from_the_windows_installer_is_updated_by_the_msi_and_comes_back_if_it_fails`
  - `connectors/rust/cli/tests/upgrade.rs::a_program_that_cargo_or_docker_takes_care_of_is_left_to_them`
  - `connectors/rust/cli/tests/packaging.rs::both_images_say_that_docker_takes_care_of_the_program`

### UC-CLI-078

**Caso:** Os pacotes `.deb` e `.rpm`  
**Então:** instalam o binário estático em `/usr/bin`, são conferidos no Debian e no Fedora pelo `package.sh --check` no CI, e vão para a Release.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/packaging.rs::the_linux_packages_install_the_static_binary_in_usr_bin_and_go_to_the_release`

### UC-CLI-079

**Caso:** O instalador do Windows (`.msi`)  
**Então:** instala para o usuário atual sem administrador, inclui a pasta no PATH, leva tudo embora quando removido (`package.ps1 -Check` no CI) e vai para a Release.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/tests/packaging.rs::the_windows_installer_needs_no_administrator_and_goes_to_the_release`

### UC-CLI-080

**Caso:** `/` e um texto, numa lista da interface (D397)  
**Então:** cada tecla já filtra, sem `Enter`; as letras são texto e não atalhos, as setas andam pelo que sobra, todas as palavras precisam estar no item, e um texto vazio mostra tudo de novo.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/filter/tests.rs::each_key_filters_and_an_empty_text_shows_everything_again`
  - `connectors/rust/cli/src/tui/filter/tests.rs::every_word_has_to_be_in_the_item`
  - `connectors/rust/cli/src/tui/filter/tests.rs::the_arrows_go_through_the_list_while_typing_and_delete_does_nothing`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_filter_has_a_line_of_its_own_in_both_languages`

### UC-CLI-081

**Caso:** Navegar com uma lista filtrada (D397)  
**Então:** o filtro continua depois de abrir um item e voltar e depois de ir a outra aba, que tem o seu; `Esc` na lista limpa com o cursor no mesmo item.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/filter/tests.rs::the_filter_stays_on_while_the_person_goes_around`
  - `connectors/rust/cli/src/tui/view/tests.rs::the_filter_has_a_line_of_its_own_in_both_languages`

### UC-CLI-082

**Caso:** O filtro em todas as abas (D397)  
**Então:** nós, tópicos, tokens, perfis, gateways e transações são filtrados do mesmo jeito, e as ações só agem num item que aparece.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/filter/tests.rs::it_is_the_same_on_every_tab`
  - `connectors/rust/cli/src/tui/filter/tests.rs::the_profiles_are_filtered_by_name_and_address`

### UC-CLI-083

**Caso:** Um nome maior que a coluna (D398)  
**Então:** é cortado no meio, e a linha selecionada o mostra inteiro em quantas linhas precisar, sempre dentro da tabela.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/view/tests.rs::a_long_topic_name_is_whole_on_the_selected_row_and_cut_on_the_others`
  - `connectors/rust/cli/src/tui/view/widgets/tests.rs::a_long_name_is_cut_in_the_middle_and_keeps_both_ends`
  - `connectors/rust/cli/src/tui/view/widgets/tests.rs::the_selected_row_stays_whole_in_the_window_of_the_table`

### UC-CLI-084

**Caso:** Uma mensagem aberta maior que a caixa (D399)  
**Então:** as setas, as páginas, `Home`, `End` e a roda do mouse percorrem o corpo inteiro, em qualquer forma de mostrá-lo, e a caixa diz quais linhas estão na tela.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::a_long_body_scrolls_to_its_last_line_and_back`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::a_single_long_line_and_the_formatted_view_scroll_too`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::the_lines_are_cut_after_a_space_and_the_matches_ignore_case`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_long_message_says_where_it_is_and_highlights_the_search`

### UC-CLI-085

**Caso:** `/` e um texto numa mensagem aberta (D399)  
**Então:** toda ocorrência é destacada, sem diferenciar maiúsculas, e a tela vai até ela; `n` e `N` vão às outras; as letras digitadas nunca agem na mensagem; uma aberta a partir de uma busca na lista já está no texto.  
**Nível:** K  
**Testes:**
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::the_search_goes_to_each_match_and_wraps_round`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::while_searching_the_letters_are_text_and_never_act_on_the_message`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::a_message_found_in_the_list_opens_on_the_text`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::the_matches_are_highlighted_and_the_current_one_stands_out`
  - `connectors/rust/cli/src/tui/screens/topics/messages/body/tests.rs::the_lines_are_cut_after_a_space_and_the_matches_ignore_case`
  - `connectors/rust/cli/src/tui/view/tests.rs::a_long_message_says_where_it_is_and_highlights_the_search`

## ESC: Escrita: registro + commit, quórum, rollback, teto de commit

### UC-ESC-001

**Caso:** O coordenador gera o GUID v7 **antes** da fase de registro e calcula, pelo ID, o bloco e os nós responsáveis (primário, secundário, terciário).  
**Nível:** U, C  
**Testes:**
  - `src/core/ring/tests.rs::the_id_alone_gives_the_block_and_the_primary_secondary_and_tertiary`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C.

---

### UC-ESC-002

**Caso:** A fase 1 (registro) vai a **todos** os `replication.factor` nós responsáveis, não só ao quórum; cada um grava a mensagem como **pendente** em memória e confirma.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`

---

### UC-ESC-003

**Caso:** Atingido o quórum de confirmações do registro (primário incluso), o coordenador decide o commit, chama o commit nos nós do quórum e **continua** o registro + commit nas demais réplicas em segundo plano, sem bloquear a resposta.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`

---

### UC-ESC-004

**Caso:** A resposta ao cliente com o ID sai assim que o **commit está confirmado no quórum** (primário incluso); as réplicas fora do quórum ainda podem estar pendentes nesse instante.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-ESC-005

**Caso:** A durabilidade plena (commit confirmado em todas as `replication.factor` réplicas) é alcançada em seguida, em segundo plano.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`

---

### UC-ESC-006

**Caso:** O coordenador pode ser um dos nós de destino (inclusive o primário), sem chamada de rede para si mesmo.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-ESC-007

**Caso:** O nó que recebe a requisição é o coordenador, qualquer que seja o nó.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-ESC-008

**Caso:** O padrão de `write.quorum` é `floor(rf / 2) + 1`  
**Então:** 2 com rf 3, 3 com rf 5, 1 com rf 1.  
**Nível:** U  
**Testes:**
  - `src/config/tests.rs::write_quorum_defaults_to_floor_of_half_the_factor_plus_one`

---

### UC-ESC-009

**Caso:** `write.quorum` é validado entre 1 e `replication.factor`; fora disso, a configuração é recusada. Abaixo da maioria é aceito.  
**Nível:** U  
**Testes:**
  - `src/config/tests.rs::write_quorum_must_be_between_one_and_the_factor_and_below_the_majority_is_accepted`

---

### UC-ESC-010

**Caso:** O quórum **sempre inclui o primário**  
**Então:** com primário sem responder e secundário e terciário confirmando, o commit **não** é decidido, ainda que o número de confirmações seja o do quórum.  
**Nível:** U, C  
**Testes:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-011

**Caso:** O quórum é primário mais `write.quorum − 1` **quaisquer** outras réplicas.  
**Nível:** U, C  
**Testes:**
  - `tests/replication.rs::the_answer_comes_only_after_the_quorum_committed_whichever_node_took_the_call`

---

### UC-ESC-012

**Caso:** `write.quorum` é um valor **único** para escrita, entrega (invisibilidade) e ack.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/service/tests.rs::write_quorum_is_a_single_value_for_write_delivery_and_ack`
  - `src/config/tests.rs::there_is_only_one_write_quorum_parameter`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C.

---

### UC-ESC-013

**Caso:** Sem nós suficientes para o quórum, a operação falha **antes** de decidir (rollback do registro) e a API responde `503` `cluster.quorum-unavailable` com `Retry-After`.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-014

**Caso:** Com rf 3 e quórum 2, a escrita continua funcionando com **um** nó responsável fora do ar. Com dois fora (o primário e um), a escrita falha com `503`.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-015

**Caso:** Falha de registro num nó antes do quórum  
**Então:** o coordenador repete a chamada a esse nó conforme `write.retry.attempts` e `write.retry.backoff`.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_lost_call_is_retried_before_the_quorum_gives_up`

---

### UC-ESC-016

**Caso:** Esgotados os retries **sem quórum**  
**Então:** erro ao cliente e **rollback** a todos os nós que já haviam confirmado, para descartar o registro pendente. Nenhum nó efetivou nada.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-017

**Caso:** Um registro sem commit nem rollback é descartado sozinho depois de `write.pending.ttl`; o rollback só acelera a liberação.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_rollback_that_does_not_arrive_leaves_a_pending_that_expires_by_itself`

---

### UC-ESC-019

**Caso:** A mensagem descartada por rollback nunca aparece para um consumidor, e o ID gerado não é reaproveitado.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-020

**Caso:** Falha de registro ou commit numa réplica **fora do quórum**, depois da decisão  
**Então:** **nunca há rollback**; o coordenador insiste, dentro de `write.commit.timeout`.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`
  - `tests/replication.rs::an_ack_decided_by_the_quorum_is_not_undone_by_a_replica_that_is_down`

---

### UC-ESC-021

**Caso:** A réplica confirma dentro do teto  
**Então:** passa a contar como durável, sem novo aviso ao cliente (a resposta já foi dada).  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::an_ack_decided_by_the_quorum_is_not_undone_by_a_replica_that_is_down`

---

### UC-ESC-022

**Caso:** O teto esgota sem confirmação  
**Então:** o bloco fica abaixo do fator pleno (nunca abaixo do quórum), o evento `under-replicated` (não crítico) é gerado, `taba.write.commit_timeouts` sobe, o coordenador **continua tentando** em segundo plano, e a saúde do nó não muda.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`

---

### UC-ESC-023

**Caso:** O commit é idempotente  
**Então:** repeti-lo numa réplica que já o aplicou não tem efeito.  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::applying_a_commit_twice_changes_nothing`

---

### UC-ESC-024

**Caso:** Quando a réplica atrasada volta, o commit em segundo plano a alcança e o bloco volta ao fator pleno (a condição `under-replicated` some).  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::with_a_node_down_only_the_publications_it_owns_fail_and_the_replica_catches_up`
  - `tests/replication.rs::an_ack_decided_by_the_quorum_is_not_undone_by_a_replica_that_is_down`

---

### UC-ESC-025

**Caso:** `POST /cluster/topics/{topic}/messages/{id}/register`, `commit` e `rollback` (fases 1, 2 e abortar) respondem `200` `Ack` com o `operationId` e `accepted: true`.  
**Nível:** C  
**Testes:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-ESC-026

**Caso:** Todas as fases são **idempotentes pelo `operationId`**  
**Então:** repetir `register`, `commit` ou `rollback` devolve o mesmo `Ack`, sem efeito novo.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/replication/replica/tests.rs::repeating_register_or_commit_returns_the_same_ack_without_a_new_effect`
  - `src/cluster/replication/replica/tests.rs::repeating_rollback_returns_the_same_ack_and_the_message_never_appears`
  - `src/cluster/replication/replica/tests.rs::the_memory_of_decided_operations_forgets_the_oldest_first_and_stays_bounded`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C.

---

### UC-ESC-029

**Caso:** O `register` com `kind: "dead-letter"` cria a mensagem na dead-letter (com `deliveryCount: 0`, `invisibleUntil` nulo, `deadLetteredAt`, `deadLetterReason`) e remove a de `sourceTopic` no commit, numa operação só.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_message_that_spent_its_deliveries_moves_to_the_dead_letter_on_every_node`

---

### UC-ESC-030

**Caso:** Nó, tópico e token exigem a confirmação de **todos** os nós, sem quórum reduzido; mensagem decide por quórum.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::tokens_reach_every_node_and_a_new_node_pulls_them`

---

### UC-ESC-037

**Caso:** Ao confirmar (ack) uma mensagem, **todo nó que guarda uma cópia** (o primário e as réplicas, em memória ou em disco) grava o registro de exclusão (`id`, posição no anel e instante) no **log de excluídos** do tópico, na mesma transação que apaga a mensagem; na fila FIFO o registro acompanha a linha curta da deduplicação  
**Então:** o id fica registrado como morto em todos os nós que tinham a cópia; uma mensagem que não foi confirmada não é registrada. A mensagem que estava só em memória é registrada pelo `id` e pela posição, numa fila escrita com as outras numa transação (256 delas, a varredura, uma leitura do log ou a parada do nó; [D188](30-decisoes.md)).  
**Nível:** U e C  
**Testes:**
  - `tests/excluded_log.rs::an_ack_records_the_exclusion_on_every_node_that_keeps_a_copy`
  - `src/storage/messages/excluded/tests.rs::the_exclusions_of_messages_in_memory_wait_and_a_read_of_the_log_sees_them`
  - `src/storage/messages/excluded/tests.rs::a_full_batch_is_written_alone_and_the_sweep_and_the_stop_write_the_rest`
  - `src/storage/messages/excluded/tests.rs::the_writer_keeps_up_with_many_batches_and_a_dropped_topic_leaves_no_folder`
  - `src/storage/messages/excluded/tests.rs::an_exclusion_recorded_twice_in_a_batch_stays_one_row`
  - `src/engine/messages/tests/cost.rs::the_ack_of_a_message_in_memory_shows_in_the_log_of_excluded_messages`
  - `src/storage/messages/excluded/tests.rs::removing_with_exclusion_deletes_the_message_and_records_it_in_the_same_transaction`
  - `src/storage/messages/excluded/tests.rs::a_message_that_was_only_in_memory_is_recorded_by_its_id_and_position`
  - `src/storage/messages/excluded/tests.rs::the_fifo_ack_records_the_exclusion_together_with_the_short_row`
  - `src/storage/messages/excluded/tests.rs::rows_are_listed_by_the_ranges_of_a_block_in_id_order`

---

### UC-ESC-038

**Caso:** Ao enviar uma mensagem à dead-letter (`maxDeliveries` esgotado), todo nó que guarda uma cópia grava a exclusão no log da **fila de origem**  
**Então:** o id é morto na fila de origem e continua vivo na dead-letter (o log é por tópico).  
**Nível:** U e C  
**Testes:**
  - `tests/excluded_log.rs::the_dead_letter_records_the_exclusion_in_the_source_queue_on_every_node`
  - `src/storage/messages/excluded/tests.rs::moving_to_the_dead_letter_records_the_exclusion_in_the_source_only`

---

### UC-ESC-039

**Caso:** Operações sobre mensagens (`register`, `commit`, `rollback`) esperando o mesmo nó viajam em **menos chamadas que operações**: vão em lotes em `POST /cluster/batch`, e com `cluster.batch.max-items=1` cada uma vai numa chamada própria
**Então:** toda publicação continua `201`; as contagens de operações e de lotes da rede simulada mostram isso.
**Nível:** C
**Testes:**
  - `tests/batch.rs::operations_waiting_for_the_same_node_travel_in_fewer_calls_than_operations`
  - `tests/batch.rs::with_max_items_1_every_operation_goes_in_a_call_of_its_own`
  - `tests/batch.rs::fifo_publications_forwarded_to_the_same_node_travel_in_fewer_calls_than_publications`
  - `tests/batch.rs::a_cluster_over_the_memory_limit_publishes_delivers_and_acks_everything_with_the_operations_batched`

---

### UC-ESC-040

**Caso:** Um lote fecha quando uma vaga de envio abre, com o que estiver esperando, até `cluster.batch.max-items` e o `cluster.batch.max-bytes` brando: o que não alcança nenhum dos limites sai como está, os limites só cortam o excesso (que sai no lote seguinte, em ordem), um item acima do limite de bytes vai sozinho, e uma operação cujo chamador desistiu não é enviada
**Nível:** U
**Testes:**
  - `src/cluster/service/batch/tests.rs::a_batch_that_reaches_neither_limit_leaves_with_everything_that_was_waiting`
  - `src/cluster/service/batch/tests.rs::the_item_limit_cuts_the_batch_and_the_rest_waits_for_the_next_slot`
  - `src/cluster/service/batch/tests.rs::the_byte_limit_is_soft_an_item_above_it_goes_alone_and_never_stays_behind`
  - `src/cluster/service/batch/tests.rs::an_operation_whose_caller_gave_up_is_not_sent`

---


### UC-ESC-041

**Caso:** Um lote publicado num nó de um cluster de três nós, depois consumido em outro e confirmado numa requisição num terceiro  
**Então:** cada item chega aos donos da mensagem dele pelo mesmo registro e commit de uma publicação individual, e as operações para os outros nós viajam em menos chamadas que operações (o lote protobuf do canal); cada mensagem é entregue uma vez e cada ack é `204`; a fila termina vazia  
**Nível:** C  
**Testes:**
  - `tests/messages_batch.rs::a_batch_on_one_node_reaches_the_owners_of_every_message_and_travels_in_few_calls`

---

### UC-ESC-042

**Caso:** Um lote do cliente com outro nó responsável passa pelas duas fases em grupos (D198): as operações com os mesmos nós responsáveis são registradas, decididas e confirmadas juntas, e o lote entre nós responde a um grupo uma vez só, na ordem dele, mesmo quando os seus itens saem em lotes diferentes  
**Então:** toda publicação do lote é `201`, e as fases de um lote de 100 publicações chegam aos outros dois nós de um cluster de três nós em no máximo 12 chamadas.  
**Nível:** U, C  
**Testes:**
  - `tests/batch.rs::a_batch_of_publications_goes_through_each_phase_in_one_call_per_node_and_group`
  - `src/cluster/service/batch/tests.rs::a_group_is_answered_once_in_its_order_even_when_its_items_leave_in_different_batches`

---


## ANE: Anel de hash, blocos e papéis

### UC-ANE-001

**Caso:** O ID da mensagem vira um hash, que cai numa posição do anel, que pertence a um bloco com os nós responsáveis em ordem (primário, secundário, terciário).  
**Nível:** U  
**Testes:**
  - `src/core/ring/tests.rs::a_message_id_becomes_a_position_that_belongs_to_a_block_with_ordered_owners`

---

### UC-ANE-002

**Caso:** Qualquer nó chega ao mesmo primário para o mesmo ID, a partir só do ID e da tabela de membros.  
**Nível:** U  
**Testes:**
  - `src/core/ring/tests.rs::any_node_reaches_the_same_owners_from_the_ids_alone`

---

### UC-ANE-003

**Caso:** Os nós responsáveis por um bloco são sempre **nós físicos distintos**  
**Então:** ao percorrer o anel, posições de nós virtuais de um nó físico já escolhido são puladas.  
**Nível:** U  
**Testes:**
  - `src/core/ring/tests.rs::owners_are_distinct_physical_nodes`

---

### UC-ANE-004

**Caso:** Cada nó físico ocupa `ring.virtual-nodes` posições; mais nós virtuais distribuem melhor os blocos (a variação da quantidade de blocos por nó diminui).  
**Nível:** U  
**Testes:**
  - `src/core/ring/tests.rs::more_virtual_nodes_spread_the_blocks_more_evenly`

---

### UC-ANE-005

**Caso:** O hash do GUID v7 distribui as mensagens de forma uniforme (o timestamp nos bits altos não concentra), tanto de mensagem quanto do `id` do tópico (nó gestor).  
**Nível:** U  
**Testes:**
  - `src/core/ring/tests.rs::the_hash_spreads_time_ordered_ids_over_the_whole_ring`

---

### UC-ANE-008

**Caso:** O primário do bloco é o dono da entrega das mensagens dele.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`

---

### UC-ANE-009

**Caso:** Numa fila FIFO a posição é o hash de `id do tópico + ":" + groupId`, não o do ID da mensagem (UC-FIF-023).  
**Nível:** U  
**Testes:**
  - `src/core/ring/tests.rs::a_fifo_group_has_one_position_for_all_its_messages`

---

### UC-ANE-010

**Caso:** Quando a tabela de membros muda (entrada, saída, falha de registro), o anel é recalculado e os papéis de cada bloco mudam de acordo; sem o nó que falhou, o anel volta a ser o anterior.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/members/tests.rs::the_ring_follows_the_table`
  - `src/core/ring/tests.rs::the_ring_is_recalculated_from_the_members_and_goes_back_without_the_failed_node`
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---


## DEF: Definição de tópicos e de tokens replicada no cluster

### UC-DEF-010

**Caso:** O arquivo guarda **só a definição**  
**Então:** dados de consumo (profundidade, taxas, histogramas) nunca vão para ele.  
**Nível:** I  
**Testes:**
  - `tests/stored_definition.rs::the_file_keeps_only_the_definition_and_never_consumption_data`

---

### UC-DEF-011

**Caso:** A dead-letter não tem linha de definição na tabela `topics`  
**Então:** é derivada da fila de origem, criada e excluída na mesma operação.  
**Nível:** I  
**Testes:**
  - `src/engine/topics/tests.rs::the_dead_letter_is_derived_from_its_queue_and_never_stored`

---

### UC-DEF-012

**Caso:** Cada token é uma linha da tabela `tokens` do `_node.db` (com `id`, `name`, permissões, prefixos, datas, o sal e o hash salgado do segredo, nunca o segredo).  
**Nível:** I  
**Testes:**
  - `tests/stored_definition.rs::each_token_is_a_row_with_the_salted_hash_and_never_the_secret`

---

### UC-DEF-025

**Caso:** Cada definição tem um **dono** no anel  
**Então:** o primeiro nó ativo na posição do hash de `topic:<nome>` (ou `token:<id>`). O nó que recebe a chamada do cliente **propõe** a mudança ao dono (`definition-propose`), que decide; a API só responde quando a mudança já vale também no nó que recebeu a chamada.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::a_change_received_by_a_node_that_is_not_the_owner_is_decided_by_the_owner`
  - `tests/replication.rs::topic_definitions_reach_every_node_before_the_api_answers`

---

### UC-DEF-026

**Caso:** O dono dá a cada mudança a próxima **versão** (1, 2, 3...). Cada nó só aplica uma mudança de versão **maior ou igual** à que tem  
**Então:** repetir é inofensivo e uma mudança atrasada (versão menor) é ignorada. Todos os nós terminam na última versão.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::a_late_change_does_not_bring_a_removed_topic_back`
  - `tests/definitions.rs::each_change_gets_the_next_version_and_every_node_ends_on_the_last`

---

### UC-DEF-027

**Caso:** A remoção deixa uma **lápide** com a versão  
**Então:** uma criação ou alteração atrasada, de versão menor, não ressuscita o tópico (nem o token revogado).  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::a_late_change_does_not_bring_a_removed_topic_back`

---

### UC-DEF-028

**Caso:** Duas criações do mesmo nome ao mesmo tempo, em nós diferentes, chegam ao mesmo dono, que as serializa  
**Então:** uma responde `201` e a outra `409` `topic.already-exists`.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::two_nodes_creating_the_same_name_at_once_leave_one_topic_and_one_conflict`

---

### UC-DEF-029

**Caso:** O dono confere a mudança com o próprio estado antes de decidir  
**Então:** `create` de nome existente é `409` `topic.already-exists`; `update` ou `delete` de tópico desconhecido é `404` `topic.not-found` (de token, `token.not-found`); `delete` com `expectedId` que não confere é `409` `cluster.conflict`. Nada é aplicado em nenhum nó.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::two_nodes_creating_the_same_name_at_once_leave_one_topic_and_one_conflict`
  - `tests/definitions.rs::the_owner_refuses_a_change_that_does_not_fit_the_current_state`
  - `tests/replication.rs::topic_definitions_reach_every_node_before_the_api_answers`

---

### UC-DEF-030

**Caso:** Antes de responder, o dono grava a mudança num **herdeiro**  
**Então:** o primeiro outro dono da posição que responde. Se há outros donos e nenhum responde, a mudança é recusada com `503` `cluster.quorum-unavailable` e não é aplicada em nó algum.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::a_change_with_no_other_owner_reachable_fails_with_503`

---

### UC-DEF-031

**Caso:** Um nó que não responde não impede a mudança  
**Então:** o dono responde depois dos nós que respondem dentro de `write.commit.timeout` e o dono e o herdeiro enfileiram o estado da definição para todos os pares no quadro `definition` do canal (D127); o nó que não respondeu a recebe quando o canal volta, ou é excluído se a fila estoura. O nó que volta passa a ter a definição (ou a revogação).  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::a_topic_created_while_a_node_is_unreachable_reaches_it_when_it_returns`
  - `tests/definitions.rs::a_token_revoked_while_a_node_is_unreachable_stops_working_there_when_it_returns`

---

### UC-DEF-032

**Caso:** Dono fora do ar e ainda na tabela (até a exclusão dele)  
**Então:** a mudança falha com `503` `cluster.quorum-unavailable` e `Retry-After`, sem aplicar nada, e o cliente repete a chamada. Se o dono está em falha, o código é `node.failed`. A leitura segue local.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::a_change_whose_owner_is_unreachable_fails_with_503`

---

### UC-DEF-033

**Caso:** `POST /cluster/definitions/propose` (`DefinitionProposal`  
**Então:** tipo, operação, chave, corpo e `expectedId`) e `POST /cluster/definitions/apply` (`DefinitionApply`: tipo, chave, versão, `deleted` e corpo) respondem com o `DefinitionApply` decidido. Os streams `GET /cluster/topics` e `/cluster/tokens` levam a `version` de cada linha. O corpo do token leva só o `salt` e o `secretHash`, nunca o segredo.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `src/cluster/protocol/tests.rs::the_routes_are_the_ones_of_the_document`
  - `tests/definitions.rs::a_change_received_by_a_node_that_is_not_the_owner_is_decided_by_the_owner`

---

### UC-DEF-034

**Caso:** Tokens seguem a mesma regra, com o `id` do token como chave  
**Então:** criação, alteração e revogação passam pelo dono. A revogação vale na hora nos nós que respondem e chega ao nó que estava fora do ar quando ele volta; `token.not-found` na revogação de um token desconhecido.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::a_token_revoked_while_a_node_is_unreachable_stops_working_there_when_it_returns`
  - `tests/replication.rs::tokens_reach_every_node_and_a_new_node_pulls_them`

---

### UC-DEF-035

**Caso:** Duas cópias de uma definição com a **mesma versão e conteúdo diferente** (a nova tentativa que reaproveita a versão, ou dois nós que se achavam donos) terminam iguais em todo nó, qualquer que seja a ordem de chegada  
**Então:** vale a de **menor impressão** (SHA-256 do corpo normalizado; a remoção tem uma só). O empate é avisado no registro e contado em `taba.cluster.definitions.conflicts`; repetir a cópia igual não é empate. Vale no `apply`, na carga do nó novo e na reconciliação.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::two_copies_with_the_same_version_end_the_same_in_any_arrival_order`

---

### UC-DEF-036

**Caso:** O nó que sincroniza lê as **lápides** da origem (`GET /cluster/definitions/tombstones`  
**Então:** tipo, chave e a versão da remoção, que a origem ainda guarda) logo depois dos streams de tópicos e de tokens. Assim ele sabe a versão já usada de uma definição removida: uma criação atrasada de versão menor não a ressuscita, e a recriação do mesmo nome por ele, se virar dono, sai com a versão seguinte e não com a 1. Uma lápide menor que a versão viva que o nó tem é ignorada; maior, remove a definição.  
**Nível:** U, C  
**Testes:**
  - `tests/definitions.rs::a_new_node_learns_the_tombstones_and_a_late_creation_does_not_bring_the_topic_back`

---

### UC-DEF-037

**Caso:** O **herdeiro** também leva a definição aos pares  
**Então:** o dono grava nele com `relay` e o herdeiro enfileira o quadro `definition` para todos. Se o dono não alcança um nó (ou cai), o nó recebe a definição, e a remoção (lápide), pelo herdeiro.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::the_heir_carries_the_definition_to_a_node_the_owner_cannot_reach`

---

### UC-DEF-038

**Caso:** O nó que ficou fora do ar durante várias mudanças da mesma definição recebe só o **estado mais recente** dela quando o canal volta  
**Então:** o quadro novo substitui o antigo na fila do par. Não há lista de pendentes no dono.  
**Nível:** C  
**Testes:**
  - `tests/definitions.rs::a_node_that_was_down_gets_the_latest_state_of_each_definition_from_the_queue`

---

### UC-DEF-039

**Caso:** Cada nó grava na tabela `definition_versions` do `_node.db` a **versão** de cada tópico e de cada token que aplicou e a **lápide** de cada remoção, no mesmo ponto em que grava a definição  
**Então:** as linhas sobrevivem ao reinício do processo e são lidas na partida **junto com as definições** que o nó retoma do disco: uma linha fica só se a definição dela está lá (um tópico com o mesmo `topicId`), e a lápide fica até expirar (1 hora). A remoção da definição, o `wipe` do nó novo e a conferência final do join apagam as linhas.  
**Nível:** U e C  
**Testes:**
  - `storage/versions/tests.rs::versions_and_tombstones_with_the_topic_id_survive_reopening_the_database`
  - `storage/versions/tests.rs::saving_again_replaces_the_row_and_delete_tolerates_a_missing_one`
  - `storage/versions/tests.rs::old_tombstones_are_dropped_and_clear_empties_the_table`
  - `cluster/replication/definitions/tests.rs::the_stored_versions_of_the_definitions_that_were_loaded_come_back_with_their_topic_id`
  - `cluster/replication/definitions/tests.rs::a_tombstone_is_kept_until_it_expires`
  - `cluster/replication/definitions/tests.rs::a_live_row_without_its_definition_is_dropped`
  - `tests/definition_versions.rs::every_node_writes_the_version_and_the_tombstone_with_the_topic_id_to_its_database`
  - `tests/definition_versions.rs::a_new_node_stores_the_tombstones_it_learns_with_the_topic_id`

---

### UC-DEF-040

**Caso:** A lápide e a versão de um tópico guardam o **`topicId`** do tópico (um tópico recriado com o mesmo nome tem outro `topicId`)  
**Então:** a lápide do tópico antigo não apaga nem descreve o tópico recriado: na partida, uma linha com outro `topicId` é descartada e o tópico fica. A lápide chega ao nó novo com o `topicId` no fluxo `GET /cluster/definitions/tombstones` (campo `topicId`, opcional: quem não o traz continua entendido).  
**Nível:** U e C  
**Testes:**
  - `cluster/replication/definitions/tests.rs::a_row_of_another_life_of_the_topic_does_not_describe_the_recreated_one`
  - `tests/definition_versions.rs::every_node_writes_the_version_and_the_tombstone_with_the_topic_id_to_its_database`
  - `tests/definition_versions.rs::a_new_node_stores_the_tombstones_it_learns_with_the_topic_id`

---

### UC-DEF-041

**Caso:** Um nó **assume o disco** na partida a frio
**Então:** ele lê tópicos, tokens, versões e lápides do `_node.db`, atende com eles sem esperar o cluster, e os nós que entram os recebem dele. O log de excluídos do nó continua o da vida anterior (a data de início volta à dela), senão nenhuma vida estaria dentro da janela.
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::every_node_comes_back_at_once_and_the_one_with_the_lowest_old_id_starts_the_cluster`

---

### UC-DEF-042

**Caso:** Um nó que **entra num cluster que já está de pé**
**Então:** entra limpo: as definições do disco dele são apagadas antes da sincronização e não sobrepõem as do cluster (um tópico excluído enquanto ele estava fora não volta).
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::a_node_that_joins_a_running_cluster_does_not_impose_the_definitions_of_its_disk`

---

### UC-DEF-009

**Caso:** A definição do tópico é sempre persistida na tabela `topics` do `${storage.dir}/_node.db` (uma linha por tópico, sem arquivo por tópico), gravada no commit em cada nó, e atualizada ou removida com a definição.  
**Nível:** I, C  
**Testes:**
  - `src/storage/topics/tests.rs::saving_again_replaces_the_row`
  - `src/storage/topics/tests.rs::definitions_are_not_files_and_names_differing_in_case_are_different_topics`
  - `tests/topics.rs::definitions_are_saved_in_the_node_database_and_resumed_after_a_restart`

---

### UC-DEF-015

**Caso:** O nó novo puxa a tabela de tópicos por `GET /cluster/topics` (stream NDJSON ordenado por `id`) de um nó de **menor carga** pelo sinal de vida; empatados ou sem dado de carga, um nó **sorteado**.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_new_node_pulls_the_topic_table_after_it_joins`

---

### UC-DEF-016

**Caso:** A tabela de tópicos **não** vai na resposta do ingresso (só a tabela de nós).  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_new_node_pulls_the_topic_table_after_it_joins`

---

### UC-DEF-022

**Caso:** Os tokens são puxados por `GET /cluster/tokens` junto com a tabela de tópicos, da mesma origem e com as mesmas regras (carga direta, eventos no banco, verificação final).  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::tokens_reach_every_node_and_a_new_node_pulls_them`

---

### UC-DEF-024

**Caso:** A definição de cada tópico é gravada na tabela `topics` do `_node.db` numa transação (nunca uma linha pela metade), e nomes que só diferem em maiúsculas (`Pedidos` e `pedidos`) são tópicos diferentes, em qualquer disco.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/tests.rs::topics_that_differ_only_in_case_keep_separate_folders`
  - `src/storage/messages/tests.rs::topic_folders_are_safe_for_case_insensitive_disks`
  - `src/storage/topics/tests.rs::definitions_are_not_files_and_names_differing_in_case_are_different_topics`
  - `tests/topics.rs::definitions_are_saved_in_the_node_database_and_resumed_after_a_restart`

---


## ENT: Entrega no dono: lista de prontos, `take`, long polling

### UC-ENT-001

**Caso:** Cada mensagem tem um único dono da entrega  
**Então:** o primário do bloco. Só ele a coloca na sua lista de prontos; réplica não entra na lista.  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::only_the_owner_puts_a_message_in_the_delivery_lists`
  - `tests/replication.rs::a_publication_reaches_every_responsible_node_and_only_the_primary_owns_it`

---

### UC-ENT-002

**Caso:** Com três nós A, B e C, cada um é primário de parte das mensagens  
**Então:** a lista de prontos de cada um tem só as suas, e a união das listas é o tópico completo.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own`

---

### UC-ENT-004

**Caso:** Quando o primário de um bloco muda (entrada, saída, rebalanceamento), a thread refaz o filtro dos blocos afetados. Um bloco em sincronização não entrega.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::when_the_ring_changes_the_owner_is_recomputed_from_the_metadata`

---

### UC-ENT-008

**Caso:** A lista de prontos é mantida por tópico em cada nó, em memória, com `delivery.ready-list.size` IDs (padrão 1000).  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::the_ready_list_holds_at_most_the_configured_size_and_the_counters_stay_exact`
  - `src/engine/messages/tests/expiry.rs::a_small_ready_list_still_delivers_every_message_exactly_once`
  - `src/engine/messages/tests/bounded.rs::the_index_keeps_no_more_entries_than_the_window_and_the_list_hold`
  - `src/engine/messages/tests/bounded.rs::reopening_a_topic_rebuilds_the_counts_and_the_window_from_the_disk`
  - `src/engine/messages/tests/cluster.rs::the_owner_reserves_and_aborts_with_small_lists_as_with_large_ones`
  - `src/engine/messages/tests/bounded.rs::the_oldest_message_comes_from_the_age_order_of_memory_and_disk`

---

### UC-ENT-009

**Caso:** Uma thread repõe a lista quando o semáforo abre espaço (entrega commitada, ID que sai), repondo a quantidade que abriu, sem consultar à toa.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::only_the_room_that_opened_is_refilled_and_a_full_list_costs_nothing`
  - `src/engine/messages/index/bounded_tests.rs::when_publications_empty_the_old_side_the_refill_brings_a_batch_from_the_old_end`
  - `src/engine/messages/tests/bounded.rs::ack_and_visibility_work_on_a_message_the_index_only_counts`

---

### UC-ENT-010

**Caso:** A reposição segue a sanfona  
**Então:** dois cursores sobre as mensagens do nó (da mais antiga para a frente e da mais nova para trás, por GUID v7, em memória e em disco), alternando as duas pontas.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::the_refill_walks_two_cursors_alternating_the_oldest_and_the_newest_end`

---

### UC-ENT-011

**Caso:** A entrega consome as duas pontas de forma **intercalada**  
**Então:** a mais antiga, a mais nova, a segunda mais antiga, a segunda mais nova.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::delivery_interleaves_the_two_ends_oldest_newest_second_oldest_second_newest`

---

### UC-ENT-012

**Caso:** Uma mensagem nova que chega ao dono entra direto na lista se há lugar e o cursor da ponta nova está no fim; senão é encontrada depois pela thread.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::a_new_message_enters_the_list_if_there_is_room_and_nothing_waits_else_the_cursor_finds_it`

---

### UC-ENT-013

**Caso:** Ao receber o commit de uma entrega, o nó remove o ID da lista. O primário está sempre no quórum, então a mensagem deixa de ser candidata a nova entrega no próprio nó que a entregou no mesmo instante em que o cliente a recebe.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::a_candidate_is_reserved_until_the_quorum_commits_or_aborts`
  - `src/engine/messages/tests/cluster.rs::the_owner_reserves_and_aborts_with_small_lists_as_with_large_ones`

---

### UC-ENT-014

**Caso:** A mensagem cuja invisibilidade vence volta à lista pela posição do GUID v7, **não** pela varredura; se a lista está cheia, o ID do **meio** sai para dar lugar (a borda do lado por onde o novo ID entra: uma mensagem publicada agora toma o lugar da ponta nova e a ponta velha fica inteira, D194) e é reposto depois (nenhuma mensagem se perde).  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::a_returning_message_enters_by_its_position_and_the_middle_id_leaves_when_full`
  - `src/engine/messages/index/bounded_tests.rs::a_new_message_in_a_full_window_takes_the_place_of_the_new_side_and_keeps_the_old_one`

---

### UC-ENT-015

**Caso:** O `GET` só consulta a lista, sem varrer memória e disco a cada chamada.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::choosing_the_next_message_only_reads_the_list_and_scans_nothing`
  - `src/engine/messages/tests/expiry.rs::a_small_ready_list_still_delivers_every_message_exactly_once`
  - `src/engine/messages/tests/bounded.rs::small_lists_choose_the_same_messages_as_large_ones`
  - `src/storage/messages/tests.rs::the_end_of_a_group_is_read_by_an_index_in_id_order`

---

### UC-ENT-017

**Caso:** Cenário 2  
**Então:** lista local vazia e outro nó tem: o nó consulta a tabela em memória, escolhe um nó que tem mensagens prontas, chama `POST /cluster/topics/{topic}/messages/take`; o dono faz registro + commit e devolve a mensagem, que o nó repassa ao cliente.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own`
  - `tests/replication.rs::a_get_right_after_the_channels_reopen_still_asks_the_other_owners`

---

### UC-ENT-019

**Caso:** O peer é sorteado com **peso** proporcional às mensagens prontas informadas no sinal de vida; sem informação de quantidade, o sorteio é uniforme.  
**Nível:** U  
**Testes:**
  - `src/cluster/replication/signals/tests.rs::the_peer_is_drawn_with_a_weight_proportional_to_the_ready_ones_it_said`
  - `src/cluster/replication/signals/tests.rs::without_the_quantity_of_some_peer_the_draw_is_uniform`
  - `src/cluster/replication/signals/tests.rs::a_peer_that_said_zero_still_has_a_chance_and_every_peer_comes_once`

---

### UC-ENT-022

**Caso:** `take` num nó em drain responde lista vazia; num nó em sincronização, `503` `cluster.node-syncing`.  
**Nível:** C  
**Testes:**
  - `tests/drain_cluster.rs::a_draining_node_answers_take_empty_and_the_peers_stop_asking`

---

### UC-ENT-023

**Caso:** Cenário 3  
**Então:** nenhum nó tem mensagem: o `GET` com `waitTime > 0` vira ouvinte local, e o nó informa aos demais, uma única vez, "o tópico tem ouvintes aqui".  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_long_poll_on_one_node_is_woken_by_a_message_that_arrives_at_another`

---

### UC-ENT-024

**Caso:** Mensagem nova pronta no **próprio nó** vai direto ao primeiro ouvinte local, sem tráfego entre nós.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_long_poll_on_one_node_is_woken_by_a_message_that_arrives_at_another`

---

### UC-ENT-025

**Caso:** Mensagem nova pronta em **outro nó** com ouvinte conhecido  
**Então:** o dono envia o aviso, o nó do ouvinte faz o `take` só com aquele nó e entrega ao ouvinte. Se a mensagem já foi levada por outro, o ouvinte volta a esperar.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_long_poll_on_one_node_is_woken_by_a_message_that_arrives_at_another`

---

### UC-ENT-031

**Caso:** Métricas da entrega  
**Então:** `taba.delivery.ready`, `taba.delivery.redeliveries`, `taba.delivery.longpoll.waiting`, `taba.delivery.longpoll.outcome` (`delivered`, `empty`, `disconnected`) e `taba.delivery.take` (`in` e `out`; `delivered`, `empty`, `error`).  
**Nível:** C  
**Testes:**
  - `tests/metrics.rs::long_polling_is_counted_while_waiting_and_by_outcome`

---

### UC-ENT-032

**Caso:** Numa fila comum em cluster, o dono entrega sozinho e os outros nós responsáveis sabem da entrega depois dela (D199)  
**Então:** o `GET` não faz `commit` de entrega nem espera outro nó: entrega mesmo quando nenhum outro nó é alcançável, e esses nós ficam com a entrega de antes; quando são alcançáveis, toda cópia termina com o `receiptToken` da entrega; um ack que chega às cópias antes da publicação espera por ela e responde `204`.  
**Nível:** C  
**Testes:**
  - `tests/batch.rs::on_a_plain_queue_the_owner_delivers_alone_and_the_other_nodes_learn_of_the_delivery_after`
  - `tests/replication.rs::on_a_plain_queue_a_get_delivers_even_when_no_other_node_learns_of_the_delivery`
  - `tests/replication.rs::an_ack_that_reaches_the_copies_before_the_publication_waits_for_them_instead_of_failing`

---

### UC-ENT-033

**Caso:** Uma sessão de stream tem várias assinaturas (uma fila, uma visibilidade e um crédito cada) e espera por qualquer uma delas; o long polling do `GET` é a sessão de uma assinatura com `maxMessages` como crédito e `waitTime` como prazo  
**Então:** uma assinatura nunca recebe mais que o seu crédito; uma mensagem em qualquer fila da sessão, um crédito dado ou uma assinatura alterada a acordam; uma assinatura cancelada não pega nada; uma fila que some encerra só a sua assinatura; um `GET` com mensagens prontas responde sem esperar e sem registrar interesse no cluster; todos os testes de long polling, de cluster e de caos passam em cima dela sem alteração ([12](12-entrega.md#entrega-empurrada-o-núcleo-de-stream))  
**Nível:** U, C  
**Testes:**
  - `src/engine/stream/tests.rs::a_subscription_never_gets_more_than_its_credit`
  - `src/engine/stream/tests.rs::one_session_wakes_for_a_message_in_any_of_its_queues`
  - `src/engine/stream/tests.rs::a_cancelled_subscription_takes_nothing_and_a_deleted_queue_ends_its_own`
  - `src/engine/stream/tests.rs::the_long_poll_is_one_subscription_with_a_deadline`
  - `tests/stream.rs::a_session_on_one_node_receives_from_many_queues_published_on_any_node`

---

### UC-ENT-034

**Caso:** Um `GET` sem `waitTime` num nó que não tem mensagens prontas, enquanto um dono que os sinais dizem ter prontas está com o canal caído ou silencioso  
**Então:** `503` `delivery.unavailable` com `Retry-After`, nunca `200` vazio, que o cliente leria como fila vazia; um `GET` com `waitTime` vira ouvinte e não é afetado ([12](12-entrega.md#o-que-acontece-por-dentro), D247.1)  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_get_without_wait_answers_empty_while_the_owners_with_ready_messages_are_out_of_reach`

---


## CAN: Canal permanente entre nós e filas de sinais

### UC-CAN-001

**Caso:** Há um canal WebSocket por par de nós (malha completa), compartilhado por todos os tópicos  
**Então:** N nós têm N−1 canais cada (`taba.cluster.channel.connections`).  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::every_node_has_one_channel_to_each_other_node_and_measures_it`

---

### UC-CAN-002

**Caso:** O canal carrega só sinais pequenos, nunca o conteúdo das mensagens nem listas longas.  
**Nível:** C  
**Testes:**
  - `src/cluster/protocol/tests.rs::channel_frames_are_small_json_signals_with_a_type_and_never_carry_message_content`

---

### UC-CAN-003

**Caso:** `GET /cluster/channel` faz o upgrade para WebSocket (`101`) só para quem consta na tabela de membros; quem não consta recebe `403` `cluster.not-member` **antes** do upgrade.  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::the_node_that_joins_calls_every_member_and_only_members_are_answered`

---

### UC-CAN-004

**Caso:** Os quadros são JSON com o campo `type`  
**Então:** `keepalive`, `listeners`, `ready`, `notify`, `node-state` e `confirm`, cada um com os campos definidos.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/protocol/tests.rs::channel_frames_are_small_json_signals_with_a_type_and_never_carry_message_content`

---

### UC-CAN-005

**Caso:** O `keepalive` é uma mensagem própria (não ping/pong do WebSocket), enviada a cada `cluster.channel.keepalive.interval`, com a data e hora do nó, a carga, o resumo de monitoramento e as mensagens prontas por tópico (só tópicos com prontas, até `cluster.channel.keepalive.max-topics`).  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::the_keepalive_carries_the_time_the_state_the_version_and_the_busiest_topics_up_to_the_limit`

---

### UC-CAN-006

**Caso:** O `keepalive` **não tem `seq`**, não é confirmado nem reenviado  
**Então:** o seguinte o substitui.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/protocol/tests.rs::channel_messages_are_json_text_and_the_confirm_is_told_by_its_type`
  - `tests/channel.rs::frames_are_confirmed_after_processing_and_a_repeated_seq_is_ignored`

---

### UC-CAN-007

**Caso:** Os sinais de estado são enviados **só nas mudanças** (ouvintes 0→1 e →0; prontas vazio→não vazio e o contrário), não a cada chamada.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::the_ready_signal_fires_only_when_the_state_changes`

---

### UC-CAN-008

**Caso:** Ao abrir o canal, cada lado envia primeiro um instantâneo (um `listeners` e um `ready` para cada tópico em que o estado é verdadeiro) e só depois as mudanças. Um nó em sincronização só o consome quando fica pronto.  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::a_channel_opens_with_a_snapshot_of_the_state_the_listeners_and_the_ready_topics`

---

### UC-CAN-009

**Caso:** Todo quadro, exceto `keepalive` e `confirm`, leva `seq` crescente por canal e por sentido. O receptor devolve o `confirm` (possivelmente agrupando vários `seqs`) **depois de processar**.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/channel/queue/tests.rs::frames_have_increasing_seq_and_leave_the_queue_only_when_confirmed`
  - `tests/channel.rs::frames_are_confirmed_after_processing_and_a_repeated_seq_is_ignored`

---

### UC-CAN-010

**Caso:** O emissor só tira o sinal da fila de saída ao receber o `confirm`; se o canal cai, reenvia na reconexão o que ficou sem confirmação, e o que foi confirmado nunca se repete.  
**Nível:** C  
**Testes:**
  - `src/cluster/channel/queue/tests.rs::frames_have_increasing_seq_and_leave_the_queue_only_when_confirmed`
  - `tests/channel.rs::a_signal_without_confirm_waits_in_the_queue_and_goes_out_when_the_channel_returns`

---

### UC-CAN-011

**Caso:** Um `seq` já processado e reenviado (confirmação perdida) é ignorado pelo receptor (basta guardar o maior `seq` processado).  
**Nível:** U, C  
**Testes:**
  - `tests/channel.rs::frames_are_confirmed_after_processing_and_a_repeated_seq_is_ignored`

---

### UC-CAN-012

**Caso:** O nó que entra ou volta se conecta ativamente a cada nó da tabela que recebeu como resposta; os demais só aceitam. Um nó só aceita conexão de quem consta na sua tabela.  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::the_node_that_joins_calls_every_member_and_only_members_are_answered`

---

### UC-CAN-013

**Caso:** Queda com os dois nós vivos  
**Então:** o nó que detectar primeiro reconecta. Se os dois abrem uma conexão ao mesmo tempo, o nó de **menor hash do ID** fecha a que abriu e fica com a aberta pelo outro: sempre um canal por par.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/channel/tests.rs::of_two_connections_the_one_opened_by_the_node_with_the_larger_hash_stays`
  - `src/cluster/channel/tests.rs::the_same_side_opening_again_replaces_the_dead_connection`
  - `src/cluster/channel/tests.rs::both_nodes_keep_the_same_connection_in_any_order_of_arrival`
  - `tests/channel.rs::two_connections_at_once_end_with_a_single_channel_per_pair`

---

### UC-CAN-014

**Caso:** Reinício do processo  
**Então:** o nó perde a memória (inclusive a tabela de membros, que não é persistida) e volta como nó novo, pelo registro; é ele quem abre os canais.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node`
  - `tests/failures.rs::a_node_that_restarts_before_the_fall_is_detected_answers_wrong_node_and_is_replaced`

---

### UC-CAN-015

**Caso:** Em cada nó dono há um responsável por tópico (ativo só enquanto há ouvintes em algum nó e mensagens novas a avisar). As mensagens que ficam prontas são acumuladas por `cluster.notify.window` (padrão 100 ms) e viram **um** aviso, com a quantidade.  
**Nível:** U, C  
**Testes:**
  - `tests/notify.rs::the_ready_messages_of_a_window_become_one_notice_with_the_quantity`

---

### UC-CAN-016

**Caso:** O aviso vai a **um** nó com ouvinte por vez, revezando entre os que têm; o responsável espera `cluster.notify.wait` que o nó venha buscar (`take`). Se não vem, passa ao próximo nó com ouvinte e repete o ciclo, até acabarem as mensagens avisadas ou os nós com ouvinte.  
**Nível:** C  
**Testes:**
  - `tests/notify.rs::the_notice_goes_to_one_listener_at_a_time_and_passes_on_when_nobody_comes`

---

### UC-CAN-017

**Caso:** O aviso é uma dica  
**Então:** quem o recebe vai buscar e pode não encontrar nada (`taba.cluster.channel.notifications` com `outcome` `fetched` ou `empty`).  
**Nível:** C  
**Testes:**
  - `tests/notify.rs::a_notice_is_a_hint_that_ends_fetched_or_empty`

---

### UC-CAN-018

**Caso:** Há uma fila de saída por nó de destino (uma thread de escrita a esvazia sem bloquear quem produz) e uma fila de entrada por nó de origem (processamento separado da leitura do socket).  
**Nível:** U, C  
**Testes:**
  - `tests/channel.rs::each_peer_has_an_out_queue_and_an_in_queue_that_drain`

---

### UC-CAN-019

**Caso:** Com o canal fora, sinais de **estado** do mesmo tópico se substituem na fila (só o último importa); avisos antigos são descartados (`taba.cluster.channel.queue.dropped` com `coalesced` e `expired`).  
**Nível:** U  
**Testes:**
  - `src/cluster/channel/queue/tests.rs::state_signals_of_the_same_topic_replace_each_other_and_notices_do_not`
  - `src/cluster/channel/queue/tests.rs::old_notices_are_dropped_and_old_states_are_kept`

---

### UC-CAN-020

**Caso:** A fila de saída estoura `cluster.channel.queue.max-size` ou `cluster.channel.queue.max-age`  
**Então:** o nó com quem o canal está fora é tratado como **falho** e a votação de exclusão é aberta, sem esperar o fim das reconexões (`dropped` com `overflow`).  
**Nível:** C  
**Testes:**
  - `src/cluster/channel/queue/tests.rs::the_queue_overflows_by_size_or_by_age`
  - `tests/channel.rs::a_queue_that_waits_too_long_opens_the_vote_without_waiting_for_the_retries`

---

### UC-CAN-021

**Caso:** Reconexão **antes** de a votação concluir  
**Então:** nada muda, os nós retomam o envio dos sinais pendentes de onde pararam.  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::a_channel_that_returns_before_the_retries_end_changes_nothing`

---

### UC-CAN-022

**Caso:** Votação concluída  
**Então:** todos os nós descartam as filas (de saída e de entrada) para o nó excluído e param de acumular. Se o nó voltar, refaz o bootstrap com filas novas e vazias.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::once_the_exclusion_is_decided_the_nodes_drop_the_channel_and_the_return_starts_with_empty_queues`

---

### UC-CAN-023

**Caso:** O sinal `node-state` com `state: draining`  
**Então:** os pares deixam de pedir `take` a esse nó e de escolhê-lo como origem de carga.  
**Nível:** C  
**Testes:**
  - `tests/drain_cluster.rs::a_draining_node_answers_take_empty_and_the_peers_stop_asking`

---

### UC-CAN-024

**Caso:** Métricas do canal  
**Então:** `taba.cluster.channel.state` por peer, `rtt`, `reconnects`, `queue.out` e `queue.in` (a fila de entrada por nó de origem).  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::every_node_has_one_channel_to_each_other_node_and_measures_it`

---

### UC-CAN-025

**Caso:** A chamada do canal leva o `nodeId` do destino (`to`)  
**Então:** o processo novo que atende o mesmo IP e porta (outro ID, por exemplo um reinício rápido) responde `421` `cluster.wrong-node` antes de qualquer outra conferência, e o emissor conta o canal como caído. A votação abre, o nó antigo sai da tabela e o novo entra (D100).  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_restarts_before_the_fall_is_detected_answers_wrong_node_and_is_replaced`

---

### UC-CAN-026

**Caso:** A chamada do canal **sem** `to` (vazio) não confere o destino  
**Então:** quem chama sem saber o ID do nó que procura (a rota de teste, uma versão que não o envia) é tratado como antes, sem `421` (D100).  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::a_channel_call_without_the_destination_id_is_not_checked_against_it`

---

### UC-CAN-027

**Caso:** O quadro `membership` do canal **não é substituído nem expira**  
**Então:** ao contrário do `ready` (que o último substitui) e do `notify` (que expira), uma mudança de membros fica na fila de saída até o `confirm` do par. A fila que cresce demais já faz do par um nó falho.  
**Nível:** U  
**Testes:**
  - `src/cluster/channel/queue/tests.rs::a_membership_change_is_never_replaced_and_never_expires`

---

### UC-CAN-028

**Caso:** O quadro `definition` do canal é **substituído** pelo mais novo da mesma definição (mesmo tipo e mesma chave) na fila de saída; outro tipo ou outro nome não o substitui, e ele não expira.  
**Nível:** U  
**Testes:**
  - `src/cluster/channel/queue/tests.rs::a_definition_frame_is_replaced_by_the_newer_of_the_same_definition_and_never_expires`

---

### UC-CAN-029

**Caso:** Um canal aberto por um nó que os peers **ainda não conhecem** é recusado **sem bloquear o nó**  
**Então:** o `accept` procura o peer, pede ao `sync_members` que ajuste os canais à tabela e procura de novo; quem continua desconhecido é descartado. Ele nunca trava os peers uma segunda vez enquanto os segura (esse deadlock parava o nó para sempre: doc 36f, "Um accept de canal que travou os peers duas vezes").  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::a_channel_from_a_node_the_peers_do_not_know_yet_is_refused_without_blocking_the_node`

---

### UC-CAN-030

**Caso:** Depois de uma queda os dois nós abrem o canal, e a tentativa de um **falha depois que a conexão do outro foi aceita**  
**Então:** o canal continua de pé na conexão aceita, e o nó segue pedindo ao peer as mensagens prontas dele. A tentativa que falhou não conta para a votação.  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::an_attempt_that_fails_after_the_peer_opened_the_channel_does_not_take_it_down`

---


## INV: Invisibilidade no dono e nas réplicas

### UC-INV-001

**Caso:** Os metadados são `deliveryCount`, `invisibleUntil` (data absoluta) e `receiptToken`, guardados e replicados juntos  
**Então:** no mesmo registro + commit, em memória ou no banco local do tópico.  
**Nível:** U, C  
**Testes:**
  - `src/storage/messages/tests.rs::the_delivery_metadata_lives_in_the_message_row_and_survives_a_reopening`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C.

---

### UC-INV-003

**Caso:** O `receiptToken` é gerado pelo dono a cada entrega; o nó compara com o dos metadados no ack e no `PUT`, e responde `409` se for diferente, sem alterar nada. A alteração mantém o mesmo token.  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::the_registration_of_a_visibility_is_checked_against_the_message`

---

### UC-INV-004

**Caso:** Mensagem em memória  
**Então:** metadados em memória. Mensagem em disco: linha na tabela `messages` do banco do tópico (`id`, posição, `group_id`, `contentType`, `deliveryCount`, `invisibleUntil`, `receiptToken`), atualizada no commit e removida com a mensagem no ack. Alterar a invisibilidade de uma mensagem em disco atualiza só a linha, sem tocar no corpo.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/index/tests.rs::an_inserted_message_with_a_future_deadline_starts_in_processing`

---

### UC-INV-005

**Caso:** Os estados da mensagem para o dono  
**Então:** **pronta** (`invisibleUntil` ausente ou no passado), **invisível** (no futuro) e **removida** (ack).  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::a_message_is_ready_invisible_or_removed_by_its_deadline`

---

### UC-INV-006

**Caso:** Entrega  
**Então:** propaga novo `invisibleUntil` e novo `receiptToken`, `deliveryCount` +1, remove o ID da lista de prontos e insere ID e prazo na lista de invisíveis do dono.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::a_candidate_is_reserved_until_the_quorum_commits_or_aborts`
  - `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own`

---

### UC-INV-007

**Caso:** Alteração  
**Então:** propaga o novo `invisibleUntil`, `deliveryCount` não muda, lista de prontos não muda (com `0`, o dono insere o ID, como num vencimento) e a lista de invisíveis substitui o prazo (com `0`, remove).  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::the_visibility_can_be_changed_and_an_expired_one_is_redelivered_without_propagation`

  - `src/engine/messages/tests/cluster.rs::a_replicated_delivery_older_than_a_change_of_deadline_does_not_bring_the_deadline_back`
---

### UC-INV-008

**Caso:** Ack  
**Então:** remove a mensagem e os metadados e remove a entrada da lista de invisíveis.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::the_ack_removes_the_copy_and_only_the_owner_counts_it`
  - `tests/replication.rs::an_ack_on_any_node_removes_the_message_everywhere_and_a_stale_token_is_refused`
  - `tests/replication.rs::an_ack_of_a_gone_message_answers_404_even_when_the_primary_answers_last`

---

### UC-INV-010

**Caso:** O registro é exclusivo  
**Então:** o nó rejeita se já há outro pendente para a mensagem (`409` `cluster.conflict`) ou, numa entrega, se ela já está invisível. Na alteração e no ack, também se o `receiptToken` não confere (`409` `message.stale-receipt`). Na fila comum só o dono confere o prazo e o `receiptToken`; os outros nós só conferem que a mensagem existe (UC-INV-033).  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::the_registration_of_a_visibility_is_checked_against_the_message`
  - `tests/replication.rs::an_ack_on_any_node_removes_the_message_everywhere_and_a_stale_token_is_refused`
  - `tests/replication.rs::an_ack_of_a_gone_message_answers_404_even_when_the_primary_answers_last`
  - `src/cluster/replication/replica/tests.rs::a_register_holds_the_message_while_its_check_runs`
  - `src/cluster/replication/replica/tests.rs::a_register_whose_check_fails_releases_the_message`

---

### UC-INV-012

**Caso:** Falha antes do quórum  
**Então:** retry e, esgotado, rollback do pendente; as listas do dono **não** são tocadas e a mensagem segue como estava. Falha nas réplicas fora do quórum: sem rollback, o dono insiste até o teto.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::an_ack_that_cannot_reach_the_primary_fails_and_the_message_stays`
  - `tests/fifo_cluster.rs::a_get_whose_registrations_fail_answers_503_and_leaves_the_messages_ready`

---

### UC-INV-013

**Caso:** `POST .../visibility/register` com `kind` `delivery` (levando `deliveryCount`, token novo) ou `change` (o `receiptToken` do cliente deve conferir com o atual); `commit` e `rollback` com `OperationRef`; erros `404` `message.not-found`, `409` `cluster.conflict` e `409` `message.stale-receipt`.  
**Nível:** C  
**Testes:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-INV-014

**Caso:** O `commit` da entrega remove o ID da lista de prontos do nó, e o primário **sempre recebe** essa chamada antes da resposta ao cliente.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::a_get_on_any_node_delivers_what_the_other_nodes_own`

---

### UC-INV-016

**Caso:** O vencimento **não se propaga**  
**Então:** nada é escrito nos metadados nem enviado às réplicas; `deliveryCount` só sobe na próxima entrega.  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::the_visibility_can_be_changed_and_an_expired_one_is_redelivered_without_propagation`

---

### UC-INV-017

**Caso:** A thread do dono olha a cabeça da lista de invisíveis, dorme até o prazo dela (com um teto curto para reagir a alterações e entradas mais cedo) e, no vencimento, remove a entrada e **confere** nos metadados  
**Então:** a mensagem ainda existe, o nó ainda é dono e o prazo ainda é o da entrada; senão descarta e segue.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::the_head_is_taken_out_and_checked_and_a_pair_that_is_not_the_messages_is_dropped`
  - `src/engine/messages/tests/expiry.rs::pairs_over_the_ceiling_wait_in_the_expiry_table_and_come_back_on_time`
  - `src/engine/messages/tests/bounded.rs::reopening_a_topic_rebuilds_the_counts_and_the_window_from_the_disk`

---

### UC-INV-018

**Caso:** Passada a conferência, a mensagem entra na lista de prontos pela posição do GUID v7 (perto da ponta antiga); com a lista cheia, o ID do meio sai.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::after_the_check_the_message_joins_the_ready_list_by_its_position_and_the_middle_leaves`

---

### UC-INV-019

**Caso:** Passada a conferência com `deliveryCount ≥ maxDeliveries`, a mensagem **não** volta à lista  
**Então:** vai para a dead-letter. Mensagem vencida por `ttl` também é descartada, sem voltar.  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::the_owner_queues_the_dead_letter_move_once_and_can_try_again_after_a_failure`
  - `tests/replication.rs::a_message_that_spent_its_deliveries_moves_to_the_dead_letter_on_every_node`

---

### UC-INV-020

**Caso:** Na fila FIFO, a mensagem que volta é a cabeça do grupo; o grupo deixa de estar ocupado e entra na lista de prontos pela posição do ID, sem a regra do meio da lista.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/tests.rs::in_a_fifo_queue_the_returning_message_is_the_group_head_and_frees_the_group`
  - `src/engine/messages/index/bounded_tests.rs::on_a_fifo_queue_the_ready_list_has_no_ceiling_and_no_middle_rule`
  - `src/engine/messages/tests/bounded.rs::small_lists_choose_the_same_messages_as_large_ones`

---

### UC-INV-021

**Caso:** Se a lista de invisíveis esvazia e ainda há linhas na tabela de expiração, a thread faz a recarga antes de dormir.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::when_the_list_empties_with_pairs_in_the_table_the_reload_is_asked_for_before_sleeping`

---

### UC-INV-022

**Caso:** A lista de invisíveis é, por tópico e só no dono, uma lista de pares (ID, `invisibleUntil`) ordenada por prazo, com no máximo `delivery.invisible-list.size` entradas; busca por ID para alteração e ack.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::the_invisible_list_is_ordered_by_deadline_with_a_ceiling_and_found_by_id`
  - `src/engine/messages/tests/bounded.rs::the_index_keeps_no_more_entries_than_the_window_and_the_list_hold`

---

### UC-INV-023

**Caso:** Regra de inclusão com a lista cheia  
**Então:** se o prazo novo é **anterior** ao último da lista, o par novo entra e o último vai para a tabela; senão o par novo vai direto para a tabela.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::with_a_full_list_an_earlier_deadline_enters_and_the_last_goes_to_the_table`

---

### UC-INV-024

**Caso:** Invariante  
**Então:** tudo na lista vence antes de tudo na tabela; a thread nunca consulta a tabela enquanto a lista não esvazia.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::the_list_always_expires_before_the_table_and_the_table_follows_every_change`

---

### UC-INV-025

**Caso:** Recarga  
**Então:** abaixo de `delivery.invisible.reload-threshold` (ou vazia), a thread lê da tabela os pares de menor `invisibleUntil` (consulta ordenada com limite pelo índice), move-os para a lista e apaga as linhas lidas.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::the_list_always_expires_before_the_table_and_the_table_follows_every_change`
  - `src/engine/messages/index/bounded_tests.rs::the_reload_starts_below_the_threshold_reads_the_earliest_and_deletes_the_rows_read`
  - `src/engine/messages/tests/expiry.rs::pairs_over_the_ceiling_wait_in_the_expiry_table_and_come_back_on_time`
  - `src/engine/messages/tests/bounded.rs::ack_and_visibility_work_on_a_message_the_index_only_counts`

---

### UC-INV-026

**Caso:** Sem entradas velhas  
**Então:** ack, alteração e nova entrega apagam ou atualizam a linha da tabela no mesmo commit que atualiza a lista. Não há remoção preguiçosa.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::the_list_always_expires_before_the_table_and_the_table_follows_every_change`
  - `src/engine/messages/tests/expiry.rs::pairs_over_the_ceiling_wait_in_the_expiry_table_and_come_back_on_time`
**Observação:** A mudança de prazo, o ack e a nova entrega apagam ou atualizam a linha no mesmo passo em que atualizam a lista; se a gravação falhar, o par fica na fila e é repetido na próxima mudança (só a entrega desfaz a operação, ver UC-INV-027).

---

### UC-INV-027

**Caso:** A gravação na tabela faz parte do commit no dono  
**Então:** se falhar, o commit não se completa e a entrega é desfeita antes da resposta ao cliente.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/expiry.rs::a_failed_table_write_undoes_the_delivery_before_the_answer`
  - `src/engine/messages/tests/cluster.rs::a_failed_table_write_undoes_a_reservation_of_the_owner`
**Observação:** Provado no caminho de um nó (`take`); o caminho do cluster (`take_candidates`) aplica a mesma regra, mas ainda não tem teste.

---

### UC-INV-028

**Caso:** Com a lista com espaço, nenhuma escrita além dos metadados.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/index/bounded_tests.rs::with_room_in_the_list_nothing_is_written_beyond_the_metadata`

---

### UC-INV-029

**Caso:** Novo dono de um bloco  
**Então:** ao terminar a sincronização, percorre os metadados das mensagens de que agora é primário: as com `invisibleUntil` no futuro entram na lista de invisíveis (ou na tabela de expiração, pela regra de inclusão) e as demais viram candidatas da lista de prontos.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::when_the_ring_changes_the_owner_is_recomputed_from_the_metadata`

---

### UC-INV-030

**Caso:** Quem deixa de ser dono não limpa nada na hora  
**Então:** as entradas que restarem falham na conferência de dono e são descartadas quando lidas.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::when_the_ring_changes_the_owner_is_recomputed_from_the_metadata`

---

### UC-INV-033

**Caso:** Uma cópia de uma mensagem de fila comum que não é a dona dela (D199)  
**Então:** no registro de uma entrega, de uma alteração ou de um ack ela só confere que a mensagem existe (uma que falta continua `404`), e uma entrega que o dono já fez, aplicada nela, nunca a leva de volta a um `deliveryCount` anterior (uma atrasada não muda nada, e uma de uma mensagem que ela não tem mais é ignorada).  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::on_a_plain_queue_a_copy_that_is_not_the_owner_only_checks_that_the_message_exists`
  - `src/engine/messages/tests/cluster.rs::a_replicated_delivery_never_takes_the_copy_back_to_an_earlier_delivery`

  - `src/engine/messages/tests/cluster.rs::a_replicated_delivery_older_than_a_change_of_deadline_does_not_bring_the_deadline_back`
---


## ARM: Armazenamento: memória, overflow, SQLite, integridade

### UC-ARM-001

**Caso:** A mensagem é gravada primeiro em memória; ao atingir `memory.limit`, as excedentes são persistidas em disco.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/tests.rs::what_does_not_fit_in_memory_overflows_to_disk`
  - `tests/messages.rs::messages_over_the_memory_limit_overflow_to_disk_and_come_back_intact`
  - `tests/messages.rs::without_a_memory_limit_nothing_goes_to_disk_by_overflow`
  - `src/engine/messages/tests/cluster.rs::asking_whether_a_message_is_in_memory_does_not_hold_the_map_of_topics_while_it_waits_for_the_topic`
  - `tests/batch.rs::a_cluster_over_the_memory_limit_publishes_delivers_and_acks_everything_with_the_operations_batched`

---

### UC-ARM-002

**Caso:** O corpo vai para o banco do tópico com os **bytes crus**, sem reserializar nem codificar: na própria linha até `storage.body.inline-max` (256 bytes), acima disso na tabela `bodies`; o `contentType` fica no metadado. Um arquivo `${id}.body` antigo ainda é lido e apagado com a mensagem, e nada grava um
**Nível:** U, I
**Testes:**
  - `src/engine/messages/tests.rs::what_does_not_fit_in_memory_overflows_to_disk`
  - `src/storage/messages/tests.rs::a_message_is_a_row_with_its_body_in_the_topic_database_and_no_file`
  - `src/storage/messages/tests.rs::a_body_above_the_inline_limit_goes_to_the_bodies_table_and_leaves_with_its_message`
  - `src/storage/messages/tests.rs::a_zero_inline_limit_puts_every_body_in_the_bodies_table`
  - `src/storage/messages/tests.rs::the_body_files_of_the_old_layout_are_still_read_and_leave_with_their_message`
  - `src/storage/messages/tests.rs::evicting_a_body_keeps_the_row_wherever_the_body_was`
  - `src/storage/messages/tests.rs::moving_a_message_takes_its_body_to_the_other_topic`
  - `src/storage/messages/tests.rs::the_position_index_of_the_excluded_log_is_created_when_a_block_is_read`
  - `tests/messages.rs::messages_over_the_memory_limit_overflow_to_disk_and_come_back_intact`
---

### UC-ARM-003

**Caso:** Ao ler uma mensagem que não está em memória, ela é buscada no disco pelo mesmo caminho.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::delivery_merges_memory_and_disk_in_id_order_with_the_exact_bytes`
  - `tests/messages.rs::messages_over_the_memory_limit_overflow_to_disk_and_come_back_intact`

---

### UC-ARM-004

**Caso:** A memória não é dividida de forma fixa entre os tópicos  
**Então:** tópicos de maior taxa de leitura ficam com mais mensagens em memória; os de menor taxa vão para disco primeiro.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests.rs::a_new_topic_keeps_its_reserve_by_pushing_the_excess_of_a_low_rate_topic_to_disk`
  - `src/engine/messages/tests.rs::above_its_reserve_a_topic_only_takes_memory_from_topics_that_are_read_less`
  - `src/engine/messages/tests.rs::a_topic_that_is_read_more_is_never_demoted_by_one_that_is_read_less`

---

### UC-ARM-005

**Caso:** A taxa de leitura é a média móvel das mensagens consumidas por segundo na janela `memory.rate.window` (5 minutos), a mesma de `publishRate` e `consumeRate`.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/rates/tests.rs::the_rate_is_the_moving_average_over_the_window`
  - `src/engine/messages/rates/tests.rs::what_left_the_window_stops_counting`
  - `src/engine/messages/rates/tests.rs::several_events_in_one_second_share_a_bucket`
  - `src/engine/messages/rates/tests.rs::publish_and_consume_are_counted_apart`
  - `src/engine/messages/tests.rs::above_its_reserve_a_topic_only_takes_memory_from_topics_that_are_read_less`
  - `src/engine/messages/tests.rs::publish_and_consume_rates_are_tracked_per_topic`
  - `src/storage/messages/tests.rs::the_rows_of_a_block_come_by_position_in_id_order_with_range_and_limit`
  - `src/storage/messages/tests.rs::the_end_of_a_group_is_read_by_an_index_in_id_order`

---

### UC-ARM-006

**Caso:** Cada tópico tem uma reserva em memória (`memory.topic.reserve`, 1000 mensagens), **independente da taxa**  
**Então:** um tópico novo, sem histórico de leitura, não começa jogando as primeiras mensagens em disco. A divisão pela taxa vale só acima das reservas.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests.rs::a_new_topic_keeps_its_reserve_by_pushing_the_excess_of_a_low_rate_topic_to_disk`

---

### UC-ARM-007

**Caso:** O que permanece em memória são as mensagens da lista de prontos e as recém-chegadas; o resto é candidato a disco, começando pelo tópico de menor taxa. Não se usa LRU/LFU.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests.rs::demotion_takes_the_middle_of_the_ready_list_and_keeps_the_ends`
  - `src/engine/messages/tests.rs::messages_in_processing_are_demoted_before_the_ready_ones`

---

### UC-ARM-008

**Caso:** A lista de prontos e as mensagens em memória não mudam por causa do banco  
**Então:** ele só cuida do que está em disco.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests.rs::the_database_only_holds_what_is_on_disk_and_memory_messages_never_touch_it`

---

### UC-ARM-009

**Caso:** `taba.storage.*`  
**Então:** memória usada e limite, mensagens em memória e em disco, disco usado e livre, overflow, leituras de disco e de memória, duração e erros de disco.  
**Nível:** I  
**Testes:**
  - `tests/metrics.rs::storage_metrics_count_overflow_and_reads_by_tier`
  - `tests/metrics.rs::free_disk_space_is_a_metric_and_below_the_minimum_is_storage_pressure`

---

### UC-ARM-010

**Caso:** Cada nó mantém um banco por tópico, `${topic}/_topic.db`, estritamente local  
**Então:** nunca é copiado, enviado nem sincronizado com outros nós.  
**Nível:** I  
**Testes:**
  - `src/storage/messages/tests.rs::a_message_is_a_body_file_plus_a_row_in_the_topic_database`
  - `tests/messages.rs::messages_over_the_memory_limit_overflow_to_disk_and_come_back_intact`

---

### UC-ARM-011

**Caso:** A tabela `messages` tem uma linha por mensagem em disco (`id`, posição no anel, `group_id`, `contentType`, `deliveryCount`, `invisibleUntil`, `receiptToken`; na FIFO, `deduplicationId` e `deleteAt`) com índices por `id`, `invisibleUntil`, posição, `(group_id, id)`, `(group_id, deduplicationId)` e `deleteAt`.  
**Nível:** I  
**Testes:**
  - `src/storage/messages/tests.rs::a_message_is_a_body_file_plus_a_row_in_the_topic_database`
  - `src/storage/messages/tests.rs::a_topic_database_from_before_the_fifo_columns_is_upgraded_in_place`

---

### UC-ARM-012

**Caso:** A tabela `expiry` guarda os pares que não couberam na lista de invisíveis, com índice por prazo.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/expiry.rs::pairs_over_the_ceiling_wait_in_the_expiry_table_and_come_back_on_time`
  - `src/storage/messages/tests.rs::the_expiry_table_keeps_the_pairs_that_did_not_fit_ordered_by_deadline`

---

### UC-ARM-013

**Caso:** Toda **escrita** no banco de um tópico passa por um **escritor único**: as frequentes entram na fila de escrita do tópico, e a primeira chamada que espera grava tudo o que espera numa transação (commit em grupo, D192); um lote do motor põe as escritas na fila, solta o tópico e só então espera o commit. As leituras usam conexões só de leitura em modo WAL, veem o que ainda está na fila e não esperam o escritor; as páginas e as consultas da `expiry` aplicam a fila sobre um instantâneo fixado em vez de esperá-la, e o commit de uma entrega é esperado por uma thread de fundo (D193)
**Então:** cada chamada recebe o resultado da própria escrita, uma escrita recusada falha só para quem a fez, e nada gravado se perde com escritores concorrentes.
**Nível:** U, I
**Testes:**
  - `src/engine/messages/tests.rs::a_slow_topic_never_blocks_the_other_topics`
  - `src/storage/messages/tests.rs::a_deferred_batch_keeps_every_write_and_leaves_the_connection_usable`
  - `src/storage/messages/writer/tests.rs::a_queued_write_is_seen_by_every_read_before_its_commit`
  - `src/storage/messages/writer/tests.rs::concurrent_writers_share_commits_and_lose_nothing`
  - `src/storage/messages/writer/tests.rs::a_refused_write_fails_only_its_caller_and_the_rest_of_the_round_commits`
  - `src/storage/messages/writer/tests.rs::a_read_by_id_does_not_wait_for_the_writer`
  - `src/storage/messages/writer/tests.rs::a_page_merges_the_queue_without_waiting_for_the_writer`
  - `src/storage/messages/writer/tests.rs::a_page_over_a_queue_larger_than_the_page_matches_the_committed_one`
  - `src/storage/messages/writer/tests.rs::the_page_statement_is_not_prepared_again_on_each_run`
  - `src/storage/messages/writer/tests.rs::a_detached_write_reaches_the_database_without_anyone_waiting`
---

### UC-ARM-014

**Caso:** Ordem de gravação
**Então:** a linha e o corpo são gravados e apagados numa transação, então uma queda deixa os dois ou nenhum; um arquivo de corpo antigo é apagado depois da linha.
**Nível:** U, I
**Testes:**
  - `src/engine/messages/tests.rs::a_message_on_disk_is_delivered_again_and_acked_like_any_other`
  - `src/storage/messages/tests.rs::a_body_above_the_inline_limit_goes_to_the_bodies_table_and_leaves_with_its_message`
  - `src/storage/messages/tests.rs::the_body_files_of_the_old_layout_are_still_read_and_leave_with_their_message`
  - `src/storage/messages/tests.rs::removing_deletes_the_row_and_then_the_file`
  - `tests/messages.rs::messages_over_the_memory_limit_overflow_to_disk_and_come_back_intact`
---

### UC-ARM-015

**Caso:** O nó que reinicia depois de uma queda volta como novo e refaz a partir do cluster.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-ARM-017

**Caso:** `storage.db.synchronous` (padrão `NORMAL` com WAL) é aplicado ao abrir o banco.  
**Nível:** I  
**Testes:**
  - `src/storage/db/tests.rs::opens_in_wal_mode_with_the_configured_synchronous`
  - `tests/topics.rs::definitions_are_saved_in_the_node_database_and_resumed_after_a_restart`

---

### UC-ARM-021

**Caso:** O nó cria `storage.dir` (padrão `/var/lib/taba`, a última pasta se chama `taba`) ao iniciar; se não conseguir criar ou gravar, não sobe.  
**Nível:** I  
**Testes:**
  - `tests/startup.rs::a_storage_dir_that_cannot_be_created_stops_startup`
  - `tests/startup.rs::startup_creates_storage_dir_when_missing`

---

### UC-ARM-022

**Caso:** Um nó que perde um bloco (mudança do anel) **não apaga nada na hora**  
**Então:** continua guardando as mensagens do bloco e pode servir de origem de sincronização. Só apaga (memória, `.body` e linhas do banco, por faixa da posição no anel) quando **todo o cluster está íntegro**.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/blocks.rs::copies_of_blocks_the_node_no_longer_serves_are_forgotten_and_the_rest_stay`
  - `tests/sync.rs::a_node_that_lost_a_block_keeps_its_messages_until_the_whole_cluster_is_ready`

---

### UC-ARM-023

**Caso:** Se o nó novo não chega a ficar saudável, o anel volta ao anterior e o nó antigo volta a ser o responsável, com as mensagens intactas, sem nada a refazer. Se o anel mudar de novo antes da limpeza, o nó recalcula quais blocos ainda não são dele.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_node_that_lost_a_block_keeps_its_messages_until_the_whole_cluster_is_ready`

---

### UC-ARM-024

**Caso:** Mensagem recebida como réplica ou publicada em modo drain vai direto para disco (limite de memória efetivo zero).  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests.rs::drain_saves_everything_in_memory_to_disk`

---

### UC-ARM-026

**Caso:** O log de excluídos tem **limite de idade** (`storage.excluded.max-age`, 24 h) e **de tamanho** (`storage.excluded.max-size`, 100 MB, somando todos os tópicos)  
**Então:** os registros mais antigos saem primeiro, de qualquer tópico, até o log caber; a poda roda a cada 30 s, e uma poda de centenas de milhares de linhas deixa as escritas do tópico passarem no meio (pedaços pela fila de escrita, PRB-090).  
**Nível:** U  
**Testes:**
  - `src/storage/messages/excluded/tests.rs::the_limits_drop_the_oldest_rows_first_and_move_the_start_forward`
  - `src/storage/messages/excluded/tests.rs::the_size_limit_counts_every_topic_and_drops_the_oldest_of_all`
  - `src/storage/messages/excluded/tests.rs::a_large_trim_lets_the_writes_of_the_topic_go_in_between`

---

### UC-ARM-027

**Caso:** O log guarda a **data de início da gravação contínua**: começa na criação do log (no `_node.db`, sobrevive ao reinício) e só avança quando um registro é descartado por um limite  
**Então:** ela passa a ser o instante do registro mais novo descartado; sem descarte, um cluster sem exclusões por dias continua cobrindo esses dias.  
**Nível:** U  
**Testes:**
  - `src/storage/messages/excluded/tests.rs::the_limits_drop_the_oldest_rows_first_and_move_the_start_forward`
  - `src/storage/messages/excluded/tests.rs::the_start_of_the_recording_does_not_move_without_a_discarded_row`
  - `src/storage/messages/excluded/tests.rs::the_start_of_the_recording_is_kept_in_the_node_database`

---

### UC-ARM-028

**Caso:** O log de uma **vida passada** é incorporado ao atual (`import_excluded`) e a data de início só recua se o intervalo antigo e o atual se encontram, sem buraco  
**Então:** os registros somam (o instante mais antigo de um `id` fica); com buraco, a data de início continua onde está.  
**Nível:** U  
**Testes:**
  - `src/storage/messages/excluded/tests.rs::a_past_life_adds_its_rows_and_moves_the_start_back_only_if_there_is_no_hole`

---

### UC-ARM-029

**Caso:** O registro é gravado na **mesma transação** que apaga a mensagem, com `storage.db.synchronous` como configurado (`NORMAL` por padrão): sem fsync extra no ack. Um banco de tópico de versão anterior ganha a tabela `excluded` ao abrir  
**Então:** a mensagem some e o registro existe, ou nenhum dos dois; nenhuma sincronização além da configurada.  
**Nível:** U  
**Testes:**
  - `src/storage/messages/excluded/tests.rs::removing_with_exclusion_deletes_the_message_and_records_it_in_the_same_transaction`
  - `src/storage/messages/excluded/tests.rs::recording_adds_no_synchronization_beyond_the_configured_one`
  - `src/storage/messages/excluded/tests.rs::a_topic_database_from_before_the_log_gets_the_table`

---

### UC-ARM-030

**Caso:** Um banco de tópico de versão anterior, com os índices `messages_group_dedup` e `messages_delete_at` cobrindo todas as linhas, é aberto
**Então:** os dois viram parciais (só as linhas com `deduplication_id`, só as linhas curtas com `delete_at`), e a varredura das linhas curtas do ack FIFO ainda as acha.
**Nível:** U
**Testes:**
  - `src/storage/messages/writer/tests.rs::the_indexes_of_fifo_columns_become_partial_when_an_old_database_opens`

---


## ING: Entrada de nó (bootstrap)

### UC-ING-001

**Caso:** Com `replication.factor` acima de 1, sem `cluster.entry-address` o nó **não sobe** (com fator 1 o nó parte sozinho).  
**Nível:** I  
**Testes:**
  - `src/config/tests.rs::the_entry_address_must_be_host_and_port`
  - `tests/startup.rs::a_cluster_without_the_entry_address_does_not_start`

---

### UC-ING-002

**Caso:** Ao iniciar, o nó chama `GET /cluster/nodes` pelo endereço do balanceador (porta do cluster) e recebe a `MemberTable` (`version` e `members` com `nodeId`, `addresses`, `port`, `state`). Qualquer nó responde; um chamador que ainda não é membro é aceito.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::the_first_node_starts_the_cluster_alone`
  - `tests/cluster.rs::the_first_node_starts_the_cluster_even_when_the_balancer_sends_the_listing_to_itself`
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`
  - `tests/cluster.rs::only_members_call_the_phase_routes_but_anyone_lists_and_asks_to_join`
  - `tests/cluster_api.rs::the_cluster_port_serves_only_cluster_routes_and_the_client_port_none`

---

### UC-ING-003

**Caso:** O nó escolhe um membro **ao acaso** da lista e envia `POST /cluster/nodes/join` (`JoinRequest`  
**Então:** `nodeId`, `addresses`, `port`, `version`), numa única requisição síncrona; esse membro coordena o registro. Se o membro não responde, tenta outro da lista.  
**Nível:** C  
**Testes:**
  - `src/cluster/protocol/tests.rs::the_join_request_has_the_documented_fields`
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`
  - `tests/cluster_api.rs::the_join_route_registers_the_node_and_answers_with_the_table`

---

### UC-ING-004

**Caso:** Se a listagem falha, o nó tenta de novo a cada `cluster.bootstrap.retry.interval`.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::without_the_first_node_flag_the_node_keeps_trying_and_stays_out_of_rotation`

---

### UC-ING-005

**Caso:** Só o **primeiro nó** de um cluster novo (`cluster.first-node=true`), quando a listagem não encontra ninguém, inicia o cluster sozinho como único membro. Sem a flag, a listagem sem resposta é erro e o nó tenta de novo.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::the_first_node_starts_the_cluster_alone`
  - `tests/cluster.rs::without_the_first_node_flag_the_node_keeps_trying_and_stays_out_of_rotation`

---

### UC-ING-006

**Caso:** `GET /cluster/nodes` num nó que ainda não tem a tabela (sincronizando)  
**Então:** `503` `cluster.node-syncing`.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::a_node_that_has_no_table_yet_answers_503`
  - `tests/cluster_api.rs::a_node_without_the_table_answers_503_with_retry_after`

---

### UC-ING-007

**Caso:** O nó se auto-nomeia com um **GUID v7** a cada início do processo, só em memória, e se identifica por ele, inclusive no pedido de ingresso.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/protocol/dto_tests.rs::the_node_names_itself_with_a_new_guid_v7_at_each_start_and_the_join_request_carries_it`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C.

---

### UC-ING-008

**Caso:** A tabela de membros guarda o IP e a **porta do cluster** de cada nó, e toda chamada entre nós vai direto a eles, sem balanceador (só o `GET /cluster/nodes` inicial passa por ele).  
**Nível:** C  
**Testes:**
  - `src/cluster/members/tests.rs::callers_are_recognized_by_the_addresses_in_the_table`
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`

---

### UC-ING-009

**Caso:** O membro que recebe o `join` **testa os IPs** informados, conectando de volta à porta do cluster. Falha  
**Então:** `422` `cluster.join-unreachable`, o nó é excluído e repete o bootstrap.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::a_new_node_the_member_cannot_connect_back_to_is_refused`

---

### UC-ING-010

**Caso:** Conexão bem-sucedida  
**Então:** o membro envia a **todos os nós** o pedido de registro (`POST /cluster/nodes/register`, fase 1); com todos confirmando, envia o commit (`POST /cluster/nodes/commit`, fase 2), e só então responde ao nó novo com a tabela, já efetivada em todo o cluster.  
**Nível:** C  
**Testes:**
  - `src/cluster/members/tests.rs::register_leaves_the_change_pending_and_commit_makes_it_effective`
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`
  - `tests/cluster_api.rs::the_join_route_registers_the_node_and_answers_with_the_table`

---

### UC-ING-011

**Caso:** O nó novo recebe só a tabela de nós; a tabela de tópicos (e a de tokens) ele puxa depois por stream de um nó do cluster.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`

---

### UC-ING-013

**Caso:** Confirmação de **todos** os nós, sem quórum reduzido  
**Então:** com um nó sem confirmar o registro, o ingresso não se efetiva.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---

### UC-ING-014

**Caso:** `POST /cluster/nodes/register` com outra operação pendente  
**Então:** `409` `cluster.conflict`; `commit` de operação desconhecida: `404` `cluster.operation-unknown`.  
**Nível:** C  
**Testes:**
  - `src/cluster/members/tests.rs::all_three_phases_are_idempotent_by_operation_id`
  - `src/cluster/members/tests.rs::a_second_change_while_one_is_pending_is_a_conflict`
  - `src/cluster/members/tests.rs::commit_and_rollback_of_an_unknown_operation_are_unknown`
  - `tests/cluster.rs::a_second_pending_registration_conflicts_and_unknown_operations_are_refused`
  - `tests/cluster_api.rs::the_bodies_of_the_cluster_routes_are_validated`

---

### UC-ING-015

**Caso:** Falha **antes do commit** (teste de conexão, ou fase de registro sem confirmação de todos)  
**Então:** rollback do registro pendente, o nó é excluído (não chega à tabela), e o `join` responde `503` `cluster.registration-failed`.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---

### UC-ING-016

**Caso:** Os blocos que o nó assumiria são rebalanceados entre os restantes  
**Então:** o anel é recalculado sem esse nó.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---

### UC-ING-017

**Caso:** Nova tentativa  
**Então:** o nó repete o bootstrap do começo a cada `cluster.bootstrap.retry.interval` até `cluster.bootstrap.retry.max-attempts` (`0` = sem limite); esgotado, o nó encerra com erro. O mesmo intervalo vale para falha na listagem, no ingresso e na sincronização.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::the_node_gives_up_after_the_maximum_attempts`
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---

### UC-ING-018

**Caso:** Falha **no commit** (registro já confirmado por todos)  
**Então:** não é desfeita; o membro insiste até `write.commit.timeout`, não aborta o nó novo, e o `join` responde `503` `cluster.commit-timeout` (o nó foi aceito). Antes de repetir, o nó consulta `GET /cluster/nodes`.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::a_commit_that_does_not_arrive_does_not_undo_the_join`

---

### UC-ING-020

**Caso:** `taba.cluster.bootstrap.failures` conta as falhas por `reason` (teste de conexão, fase 1, fase 2); falha de bootstrap gera log `error`.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::a_member_that_does_not_confirm_aborts_the_join_and_the_node_tries_again`

---

### UC-ING-021

**Caso:** Ao assumir a posição no anel, o nó passa a ser responsável por blocos como primário, secundário, terciário etc., e inicia a sincronização (casos `SIN`).  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-ING-022

**Caso:** Prontidão  
**Então:** o nó só fica pronto (`/health/ready` `200`) quando termina toda a sincronização. Até lá consta na tabela e confirma registros gravando-os no banco de eventos, mas **não atende clientes, não coordena e não entrega**.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-ING-023

**Caso:** Depois de pronto, o nó passa a ser também nó gestor das filas voláteis cujo `id` cai na sua faixa do anel.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::the_managed_set_is_derived_from_the_table_and_a_new_node_manages_only_once_ready`

---

### UC-ING-024

**Caso:** O estado do nó passa por `joining` e `syncing` até `active` (`taba.node.state`); `/health/ready` informa `bootstrapping` e `syncing` como motivo.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-ING-027

**Caso:** Uma versão (época) da tabela de membros diferente entre nós indica propagação incompleta (condição `membership-divergent`, `taba.cluster.members.version`).  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::nodes_join_through_the_balancer_and_end_with_the_same_table`

---

### UC-ING-028

**Caso:** Cada listagem de membros pelo `cluster.entry-address` abre uma **conexão nova** (`Connection: close`), sem reaproveitar a de uma tentativa anterior  
**Então:** o balanceador decide o nó por conexão, e uma conexão reaproveitada prenderia o bootstrap do nó que reinicia no próprio nó (que ainda não tem a tabela e responde `cluster.node-syncing`).  
**Nível:** C  
**Testes:**
  - `src/cluster/transport/http/tests.rs::every_node_listing_opens_a_new_connection_so_the_balancer_can_pick_another_node`

---

### UC-ING-029

**Caso:** Um nó de versão **mais nova** entra num cluster com nós de versão anterior  
**Então:** ele os **retira, um a um**, pelo drain que já existe (a versão de cada membro vem do `version` do `NodeStatus`). O drain seguinte só começa depois que o anterior saiu da tabela; no máximo um membro está em `draining` por vez. O primeiro a sair é o de versão mais antiga (quem não publica versão conta como o mais antigo), e a convivência não é tratada com compatibilidade: a versão nova retira as anteriores.  
**Nível:** C  
**Testes:**
  - `tests/upgrade.rs::nodes_of_the_new_version_retire_the_old_ones_one_at_a_time`
  - `src/cluster/upgrade/tests.rs::the_newest_version_drains_the_oldest_member_first`
  - `src/cluster/upgrade/tests.rs::a_cluster_of_one_version_has_nothing_to_retire`
  - `src/cluster/upgrade/tests.rs::the_next_drain_waits_for_the_previous_one_to_leave`

---

### UC-ING-030

**Caso:** O drain do upgrade ainda não pode começar  
**Então:** ele **espera** se o cluster ficaria com menos de **3 nós ativos** depois do drain, se o nó que age ainda não está `active` (ou está em drain), se algum membro está em `syncing`, ou se algum membro não respondeu a consulta de versão (a rodada não decide nada).  
**Nível:** C  
**Testes:**
  - `tests/upgrade.rs::the_upgrade_does_not_drain_if_fewer_than_three_would_stay_active`
  - `src/cluster/upgrade/tests.rs::the_drain_does_not_start_if_it_would_leave_fewer_than_three_active`
  - `src/cluster/upgrade/tests.rs::the_drain_does_not_start_while_the_node_is_not_ready_or_a_member_is_syncing`
  - `src/cluster/upgrade/tests.rs::a_member_that_did_not_answer_makes_the_round_decide_nothing`

---

### UC-ING-031

**Caso:** Um nó não termina o drain pedido pelo upgrade dentro do prazo (`drain.timeout` mais 30 s)  
**Então:** o upgrade **para nesse nó** (não pede o drain de outro) e a condição `upgrade-stalled` (aviso) aparece em `/health/cluster`; o operador decide cancelar o drain do nó ou pará-lo. Quando o nó sai da tabela, a condição some.  
**Nível:** U  
**Testes:**
  - `src/cluster/upgrade/tests.rs::a_drain_that_does_not_finish_in_time_stops_the_upgrade_on_that_member`
  - `src/cluster/health/tests.rs::a_stalled_upgrade_raises_its_condition_as_a_warning`

---

### UC-ING-032

**Caso:** O nó decide se envia a um par algo que só uma versão nova entende  
**Então:** só envia a quem **anunciou** uma versão igual ou maior; quem não anunciou versão, não respondeu ou ainda não foi visto conta como versão anterior. O próprio nó sempre entende o que a sua versão trouxe.  
**Nível:** C  
**Testes:**
  - `tests/upgrade.rs::a_node_is_only_sent_what_its_version_announced_support_for`
  - `src/cluster/upgrade/tests.rs::a_member_supports_what_a_version_brought_only_if_it_announced_that_version`

---

### UC-ING-033

**Caso:** Um nó de versão **anterior** entra num cluster de versão mais nova  
**Então:** ele **não drena** os mais novos: os nós novos o retiram, e os três continuam ativos.  
**Nível:** C  
**Testes:**
  - `tests/upgrade.rs::an_older_node_that_joins_is_retired_and_does_not_drain_the_newer_ones`
  - `src/cluster/upgrade/tests.rs::an_earlier_version_does_not_drain_the_newer_ones`

---

### UC-ING-034

**Caso:** Vários nós da versão mais nova veem membros anteriores ao mesmo tempo  
**Então:** só **um age**: o de menor `nodeId` entre os da versão mais nova; os outros esperam. Assim dois nós não pedem drains diferentes ao mesmo tempo.  
**Nível:** U  
**Testes:**
  - `src/cluster/upgrade/tests.rs::only_the_lowest_id_among_the_newest_acts`

---

### UC-ING-035

**Caso:** O nó compara duas versões do programa  
**Então:** vale a precedência do semver: `0.1.9` vem antes de `0.1.10`, um candidato (`-rc.N`) vem antes da sua versão final, o prefixo `v` e o sufixo `+build` não contam, e um texto que não é versão não é nem anterior nem posterior (nunca é drenado por engano).  
**Nível:** U  
**Testes:**
  - `src/cluster/upgrade/tests.rs::versions_compare_by_precedence_and_a_candidate_comes_before_its_final`

---

### UC-ING-036

**Caso:** Um disco de **versão anterior** (sem manifesto) não é migrado: não é uma vida
**Então:** o nó novo segue o caminho de hoje: põe o disco em `_previous-life`, devolve só as perdas listadas e apaga a pasta ao fim.
**Nível:** U
**Testes:**
  - `src/storage/messages/tests.rs::the_old_disk_is_set_aside_and_the_node_goes_on_with_an_empty_one`

---

### UC-ING-037

**Caso:** Enquanto um membro **não informa** desde quando grava o log de excluídos (um nó de versão anterior, ou que não responde), **nenhuma vida é restaurável**
**Então:** a data de corte do cluster fica indefinida e as vidas ficam fora da janela (seguem o caminho da lista de perdas); quando todos informam, a vida volta a ser restaurada.
**Nível:** C
**Testes:**
  - `tests/restore_lives.rs::no_life_is_restorable_while_a_member_does_not_tell_when_its_log_started`

---

### UC-ING-038

**Caso:** Uma mudança de membros está registrada e ainda sem commit, e o relógio de parede salta além do `write.pending.ttl` (uma correção do NTP, uma máquina virtual que volta)  
**Então:** a mudança continua pendente e o commit a aplica: o prazo é contado no relógio monotônico, como o dos registers das mensagens ([D245](30-decisoes.md), PRB-114); só o tempo que passou de verdade a expira  
**Nível:** U, C  
**Testes:**
  - `src/cluster/members/tests.rs::a_pending_change_expires_after_the_pending_ttl`
  - `tests/cluster.rs::a_pending_member_change_does_not_expire_when_the_wall_clock_jumps`

---


## FAL: Detecção de falhas, votação de exclusão e saída por falha

### UC-FAL-001

**Caso:** O controle de quem está online é feito pelo canal permanente em malha, sem coordenador; **não há ping separado**.  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::there_is_no_ping_apart_from_the_channel_between_the_nodes`

---

### UC-FAL-002

**Caso:** Canal que cai ou fica sem sinal de vida  
**Então:** o nó que detectou **tenta reconectar** (`cluster.channel.reconnect.retries` e `backoff`) antes de agir. Um nó travado com a conexão aberta é detectado pela falta do `keepalive`.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_stops_answering_with_the_connection_open_is_detected_and_excluded`
  - `tests/failures.rs::a_connection_the_mute_node_opens_does_not_make_it_reachable_to_the_vote`

---

### UC-FAL-003

**Caso:** Reconexão antes de esgotar as tentativas  
**Então:** nada muda (nenhuma votação é aberta).  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::a_channel_that_returns_before_the_retries_end_changes_nothing`

---

### UC-FAL-004

**Caso:** Canal ainda fora depois das tentativas  
**Então:** é aberta a votação de exclusão entre os nós do cluster.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`

---

### UC-FAL-005

**Caso:** A votação também é aberta quando a fila de saída do canal estoura o limite (`reason: queue-overflow`) e quando o nó entra em falha (`reason: node-failed`); o motivo normal é `channel-down`.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_announces_its_failure_is_excluded_while_its_channel_is_still_up`
  - `tests/failures.rs::a_queue_that_overflows_opens_the_vote_that_excludes_the_unreachable_node`

---

### UC-FAL-006

**Caso:** Enquanto a votação não conclui, os sinais para o nó ficam acumulados em memória; reconectando antes, o envio é retomado.  
**Nível:** C  
**Testes:**
  - `tests/channel.rs::a_signal_without_confirm_waits_in_the_queue_and_goes_out_when_the_channel_returns`

---

### UC-FAL-007

**Caso:** A exclusão exige `ceil(S × 51%)` votos de S saudáveis (`cluster.vote.quorum-percent`)  
**Então:** 2 de 3, 3 de 4, 3 de 5.  
**Nível:** U  
**Testes:**
  - `src/cluster/vote/tests.rs::the_quorum_is_the_ceiling_of_the_percentage_of_the_healthy_nodes`

---

### UC-FAL-008

**Caso:** Nó **saudável** é o que quem abre a votação enxerga com o canal ativo e que responde ao pedido de voto. Os suspeitos (fora do ar) **não votam e não entram na base**.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::when_several_nodes_fall_together_the_vote_goes_on_among_the_healthy_ones_one_at_a_time`

---

### UC-FAL-009

**Caso:** Se vários nós caem ao mesmo tempo (por exemplo, uma zona), a votação segue só entre os saudáveis.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::when_several_nodes_fall_together_the_vote_goes_on_among_the_healthy_ones_one_at_a_time`

---

### UC-FAL-010

**Caso:** Com menos saudáveis que `cluster.vote.min-voters` (padrão 2), nenhuma exclusão se efetiva e a condição `quorum-lost` aparece; o mínimo impede que um nó isolado exclua todos os demais.  
**Nível:** C  
**Testes:**
  - `tests/conditions.rs::with_two_of_three_nodes_out_the_quorum_is_at_risk_and_the_writes_can_fail`
  - `tests/conditions.rs::the_quorum_is_lost_only_for_who_sees_fewer_healthy_nodes_than_the_minimum`
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`
  - `tests/failures.rs::with_only_two_nodes_a_cut_excludes_nobody`

---

### UC-FAL-011

**Caso:** `POST /cluster/vote-remove` (`VoteRequest`  
**Então:** `voteId`, `candidateNodeId`, `openedBy`, `reason`) responde `VoteResponse` com `vote` `yes` ou `no`, conforme o que o votante enxerga do candidato (por exemplo, `no` se ele enxerga o canal ativo). Quem não responde não entra na base.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::vote_remove_answers_no_to_who_still_reaches_the_candidate_and_yes_to_who_does_not`

---

### UC-FAL-012

**Caso:** Com várias exclusões pendentes, elas são votadas uma de cada vez, cada uma sobre os saudáveis do momento.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::when_several_nodes_fall_together_the_vote_goes_on_among_the_healthy_ones_one_at_a_time`

---

### UC-FAL-013

**Caso:** Risco aceito  
**Então:** numa partição de rede em que os dois lados têm saudáveis suficientes, cada lado pode excluir o outro; o lado excluído, ao voltar, refaz o bootstrap do zero (e, se **os dois** excluíram, o reencontro é o UC-FAL-026).  
**Nível:** C  
**Testes:**
  - `tests/freezing.rs::an_excluded_node_that_stays_the_same_process_is_refused_until_the_freezing_ends`

---

### UC-FAL-014

**Caso:** Cluster de 3 nós com um fora do ar  
**Então:** os 2 saudáveis votam e o quórum de 2 se atinge.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`

---

### UC-FAL-015

**Caso:** Votação e resultado são registrados (`taba.cluster.vote` por `role` e `outcome`; logs `warn` e `info`).  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`

---

### UC-FAL-016

**Caso:** Atingido o quórum, o desregistro segue o protocolo de duas fases  
**Então:** `POST /cluster/nodes/unregister` (`reason: vote`) a todos os nós e `POST /cluster/nodes/commit`, que remove o nó da tabela em todo o cluster.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`

---

### UC-FAL-017

**Caso:** Falha antes do commit  
**Então:** rollback. Depois de decidido: sem rollback, o coordenador insiste dentro de `write.commit.timeout` até confirmar a remoção em todos.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::an_exclusion_that_fails_before_the_commit_rolls_back_and_the_vote_is_held_again`
  - `tests/failures.rs::once_the_exclusion_is_decided_the_commit_is_insisted_until_every_node_confirms`

---

### UC-FAL-018

**Caso:** No commit, o anel é recalculado e os blocos do nó removido são **rebalanceados** entre os restantes; os novos primários das posições dele assumem as filas voláteis que ele gerenciava, sem transferir estado.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::when_the_manager_leaves_the_new_primary_of_its_positions_takes_over`

---

### UC-FAL-019

**Caso:** `taba.cluster.membership.changes` conta por `operation`, `reason` (`vote`, `drain`), `phase` e `outcome`.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`
  - `tests/failures.rs::a_commit_that_arrives_after_the_membership_frame_is_not_counted_again_as_a_join`

---

### UC-FAL-020

**Caso:** Concluída a exclusão, todos os nós descartam as filas de sinais para aquele nó.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_stays_down_is_excluded_by_two_of_three_and_every_table_changes`

---

### UC-FAL-021

**Caso:** Entre a queda e o desregistro, as mensagens de que o nó era dono ficam sem entrega; depois do desregistro, o novo primário (herdeiro do bloco) as entrega.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::the_messages_of_the_excluded_node_wait_and_are_delivered_by_the_new_primary`

---

### UC-FAL-022

**Caso:** Depois da exclusão, cada mensagem do nó removido continua em pelo menos `replication.factor − 1` nós.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::the_messages_of_the_excluded_node_wait_and_are_delivered_by_the_new_primary`

---

### UC-FAL-023

**Caso:** Nó em **falha** (disco cheio, banco corrompido, banco de eventos acima de `cluster.sync.log.max-bytes`, ou sem origem de carga até `cluster.sync.timeout`) sinaliza isso ao cluster, e os demais ficam liberados para votar o desregistro dele.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_announces_its_failure_is_excluded_while_its_channel_is_still_up`
  - `tests/failures.rs::a_syncing_node_that_fails_is_excluded_by_the_others`
  - `tests/operations.rs::a_corrupt_topic_database_fails_the_node`

---

### UC-FAL-024

**Caso:** As condições do cluster (lista, não estado único), cada uma com severidade  
**Então:** `member-unreachable`, `node-frozen`, `syncing`, `under-replicated`, `write-quorum-at-risk` (réplicas íntegras abaixo de `write.quorum`), `quorum-lost`, `membership-divergent`, `storage-pressure`; `ok` quando nenhuma.  
**Nível:** C  
**Testes:**
  - `src/cluster/health/tests.rs::merging_nodes_unions_the_conditions_and_flags_divergent_tables`
  - `tests/conditions.rs::every_node_answers_its_status_and_a_healthy_cluster_reports_ok`
  - `tests/conditions.rs::a_node_that_does_not_answer_is_unreachable_and_the_blocks_it_leads_are_at_risk`
  - `tests/conditions.rs::a_node_that_syncs_shows_as_syncing_and_under_replicated_but_not_at_risk`

---

### UC-FAL-025

**Caso:** `under-replicated` (réplicas abaixo de `replication.factor`, mas **no ou acima** do quórum) é aviso transitório  
**Então:** as escritas continuam respondendo (menos as dos blocos cujo primário está fora do ar, até a exclusão, o que a condição `write-quorum-at-risk` anuncia: D107). `write-quorum-at-risk` é crítica: as escritas podem falhar por não fechar quórum, e também aparece quando o **primário** de algum bloco está fora do ar (o quórum sempre o inclui): D107.  
**Nível:** C  
**Testes:**
  - `tests/conditions.rs::a_node_that_does_not_answer_is_unreachable_and_the_blocks_it_leads_are_at_risk`
  - `tests/conditions.rs::with_two_of_three_nodes_out_the_quorum_is_at_risk_and_the_writes_can_fail`
  - `tests/conditions.rs::a_node_that_syncs_shows_as_syncing_and_under_replicated_but_not_at_risk`

---

### UC-FAL-026

**Caso:** O reencontro depois de uma partição em que **os dois lados** se excluíram (as tabelas têm a mesma versão e nenhum canal liga um lado ao outro)  
**Então:** de tempos em tempos (`cluster.channel.keepalive.interval` × 10) cada nó consulta a tabela de quem ele viu ser excluído; se ela é de outro cluster (sem este nó e sem nenhum membro em comum) e este lado perde (tem menos membros; num empate, o do menor `nodeId`), o nó se reagrupa como o perdedor da sondagem dos IPs antigos (UC-RTN-040): passa a memória para o disco, o disco vira a pasta de uma vida e ele entra de novo com ID novo, então o que aceitou enquanto esteve separado é restaurado no cluster unido (D181). A marca de votação de um nó que saiu da tabela é esquecida ao sair (D101). O nó que ainda está **sincronizando** quando as fontes passam a uma tabela mais nova sem ele (o ingresso que ele concluía foi desfeito por este reencontro) não espera o `cluster.sync.timeout` para entrar em falha: esquece a tabela e refaz o ingresso.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::after_a_partition_where_each_side_excluded_the_other_the_losing_side_joins_again`
  - `tests/partition.rs::the_half_that_loses_the_reunion_keeps_what_it_accepted_while_apart`
  - `tests/failures.rs::a_syncing_node_that_the_sources_excluded_redoes_the_join_instead_of_failing`

---

### UC-FAL-027

**Caso:** O nó em `failed` não atende chamadas de cliente  
**Então:** num cluster repassa a chamada a um nó são (como o nó em drain, UC-FWD); sem outro nó, e num nó só, responde `503` `node.failed` com `Retry-After`. As rotas de operação seguem (é por elas que se vê a falha). O nó continua respondendo as chamadas entre nós até ser excluído (D78.2).  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_failed_node_forwards_the_client_calls_to_a_healthy_one_until_it_leaves`
  - `tests/failures.rs::a_failed_single_node_refuses_the_client_calls_with_503`

---

### UC-FAL-028

**Caso:** Um erro fatal de disco (cheio ou corrompido) no `_node.db` (definições de tópico, tokens, estado, perdas) também põe o nó em `failed`, como nos bancos de mensagens  
**Então:** o nó não pode guardar o que o cluster já confirmou. Os demais erros valem só para a operação. O nó só sai de `failed` reiniciando o processo (num cluster, depois de excluído, entra como nó novo; D78.1, D78.3).  
**Nível:** C  
**Testes:**
  - `src/storage/db/tests.rs::a_full_disk_in_the_node_database_fails_the_node_from_any_of_its_tables`
  - `src/storage/db/tests.rs::an_error_that_is_not_fatal_in_the_node_database_does_not_fail_the_node`

---

### UC-FAL-029

**Caso:** Quando um nó cai, os saudáveis abrem a votação (cada um quando vê o canal cair; um que vê depois da exclusão acha o nó fora da tabela e não a abre), mas só o de **menor `nodeId`** entre os que votaram coordena o desregistro (fase 1 e commit); os outros esperam a vez (`k × write.commit.timeout`) e, achando o nó já fora da tabela, não registram nada (D98). O teste usa uma vez de 5 s, maior que a diferença entre os instantes em que os nós veem a queda sob carga (KI-013).  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::only_the_lowest_node_id_among_the_healthy_coordinates_the_exclusion`

---

### UC-FAL-031

**Caso:** A regra do reencontro depois da partição simétrica escolhe **um só** perdedor  
**Então:** o lado com menos membros; no empate, o lado cujo menor `nodeId` é o menor. Os dois lados, comparando as mesmas duas tabelas, chegam à mesma conclusão: um refaz o ingresso e o outro não (D101).  
**Nível:** U  
**Testes:**
  - `src/cluster/service/tests.rs::the_reunion_has_exactly_one_losing_side_the_smaller_and_in_a_tie_the_one_of_the_lowest_id`
  - `tests/failures.rs::after_a_partition_where_each_side_excluded_the_other_the_losing_side_joins_again`

---

### UC-FAL-032

**Caso:** Os nós excluídos por votação que o nó guarda para o reencontro (D101) ficam só em memória, no máximo 64 (os mais antigos saem primeiro) e deixam de ser consultados quando voltam à tabela.  
**Nível:** U  
**Testes:**
  - `src/cluster/members/tests.rs::the_excluded_nodes_kept_for_the_reunion_are_the_last_64_and_leave_when_back_in_the_table`

---

### UC-FAL-033

**Caso:** Os parâmetros do reencontro e da recuperação valem como decididos (D101, D110)  
**Então:** `cluster.reunion.interval` é dez vezes `cluster.channel.keepalive.interval` (no mínimo 1 s), `cluster.message-loss.ttl` é de 14 dias e `cluster.recovery.timeout` é de 5 minutos, e cada um pode ser trocado pela configuração.  
**Nível:** U  
**Testes:**
  - `src/cluster/service/tests.rs::the_reunion_and_recovery_parameters_default_to_what_was_decided_and_can_be_changed`

---

### UC-FAL-034

**Caso:** A exclusão forçada de um nó que não responde (D363)  
**Então:** `POST /cluster/nodes/{nodeId}/exclude` tira da tabela, sem votação, um nó que o nó chamado não alcança: num cluster de dois nós em que um caiu e o outro ficou em `quorum-lost`, o nó morto sai (`tableVersion` sobe um) e um nó novo entra no que sobrou; enquanto o nó ainda é alcançado, ou para o próprio nó, a resposta é `409 cluster.conflict`, e um nó desconhecido é `404 node.not-found`; a exclusão conta em `taba.cluster.vote` com `taba.role="forced"`; na API de clientes, só o token raiz.  
**Nível:** U, C  
**Testes:**
  - `tests/failures.rs::the_forced_exclusion_releases_a_node_left_without_voters_and_a_new_node_joins_it`
  - `src/http/auth/tests.rs::the_monitoring_routes_split_between_any_token_and_the_root_token`

---


## FRZ: Período de freezing

### UC-FRZ-001

**Caso:** Um nó desregistrado por falha que **continua o mesmo processo** (mesmo ID, mesma memória) e tenta se registrar de novo durante `cluster.freezing.duration`  
**Então:** o pedido de ingresso é rejeitado com `403` `cluster.node-frozen` e `Retry-After` com o tempo que falta.  
**Nível:** C  
**Testes:**
  - `tests/freezing.rs::an_excluded_node_that_stays_the_same_process_is_refused_until_the_freezing_ends`

---

### UC-FRZ-002

**Caso:** O cluster guarda o ID e o instante do desregistro de cada nó em freezing.  
**Nível:** C  
**Testes:**
  - `tests/freezing.rs::an_excluded_node_that_stays_the_same_process_is_refused_until_the_freezing_ends`

---

### UC-FRZ-003

**Caso:** Passado o freezing, o nó entra normalmente  
**Então:** ele volta a tentar depois do `Retry-After`, dentro do laço de nova tentativa do bootstrap.  
**Nível:** C  
**Testes:**
  - `tests/freezing.rs::an_excluded_node_that_stays_the_same_process_is_refused_until_the_freezing_ends`

---

### UC-FRZ-004

**Caso:** Não há lista de espera  
**Então:** o cluster não guarda o pedido rejeitado. A rejeição é registrada no log ("rejeitado (freezing)").  
**Nível:** C  
**Testes:**
  - `tests/freezing.rs::an_excluded_node_that_stays_the_same_process_is_refused_until_the_freezing_ends`

---

### UC-FRZ-005

**Caso:** Um **reinício** do processo gera um ID novo  
**Então:** o nó entra como nó novo, **sem freezing**.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node`

---

### UC-FRZ-006

**Caso:** A saída por **drain** não gera freezing (é voluntária e o retorno é com ID novo).  
**Nível:** C  
**Testes:**
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`
  - `tests/drain_cluster.rs::after_leaving_the_node_returns_as_a_new_node_with_a_new_id`

---

### UC-FRZ-007

**Caso:** `taba.cluster.freezing` e a condição `node-frozen` refletem os nós em freezing.  
**Nível:** C  
**Testes:**
  - `tests/freezing.rs::the_nodes_in_freezing_show_in_the_metric_and_in_the_node_frozen_condition`

---

### UC-FRZ-009

**Caso:** O freezing sobrevive a quem coordena  
**Então:** a resposta do `join` e `GET /cluster/nodes` levam `frozen` (`nodeId`, `frozenAt` em ms) com os excluídos ainda em freezing; o nó que entra depois da exclusão o instala (sem subir a `version`, e a tabela guardada não o tem), e o `join` do excluído que cair nele é recusado com `cluster.node-frozen` (D106).  
**Nível:** C  
**Testes:**
  - `tests/freezing.rs::a_node_that_joins_after_the_exclusion_inherits_the_freezing_of_the_excluded`

---

### UC-FRZ-010

**Caso:** Depois do commit da exclusão por votação, cada nó que a efetivou enfileira para **todos** os pares o quadro `frozen` (`nodeId`, `frozenAt` em ms). Quem ainda não conhecia esse freezing o guarda — mesmo com o excluído ainda na tabela dele — e o repassa aos outros pares (D106).  
**Nível:** C  
**Testes:**
  - `tests/freezing.rs::a_member_that_missed_the_exclusion_commit_learns_the_freezing_from_the_channel`

---

### UC-FRZ-011

**Caso:** O membro que estava fora do ar no commit da exclusão recebe o `frozen` quando o canal volta (a fila acumulada ou o instantâneo) e passa a recusar o `join` do excluído com `cluster.node-frozen`, antes de qualquer reconciliação da tabela.  
**Nível:** C  
**Testes:**
  - `tests/freezing.rs::a_member_that_missed_the_exclusion_commit_learns_the_freezing_from_the_channel`

---

### UC-FRZ-012

**Caso:** O `frozen` que o nó já conhece é um eco  
**Então:** ele não o repassa e não muda o instante guardado (o primeiro vale).  
**Nível:** U  
**Testes:**
  - `src/cluster/members/tests.rs::a_freezing_learned_twice_keeps_the_first_instant_and_only_the_first_is_news`

---

### UC-FRZ-013

**Caso:** Um `frozen` cujo prazo (`frozenAt` + `cluster.freezing.duration`) já passou é ignorado. Na fila de saída o `frozen` não expira nem é juntado ao de outro nó  
**Então:** só um `frozen` do mesmo `nodeId` o substitui.  
**Nível:** U  
**Testes:**
  - `src/cluster/channel/queue/tests.rs::the_frozen_signal_never_expires_and_only_the_same_node_replaces_it`
  - `src/cluster/members/tests.rs::a_freezing_that_already_ended_is_not_learned`

---

### UC-FRZ-014

**Caso:** O instantâneo que se envia ao abrir o canal leva um `frozen` para cada nó ainda em freezing (cobre a fila perdida por um reinício de quem a tinha).  
**Nível:** U, C  
**Testes:**
  - `src/cluster/members/tests.rs::the_frozen_list_has_only_the_nodes_still_in_freezing`
  - `tests/freezing.rs::the_channel_snapshot_carries_the_nodes_still_in_freezing`

---

### UC-FRZ-015

**Caso:** Um nó excluído enquanto ainda sincronizava (`syncing` na tabela) não fica em freezing: entra de novo na hora, com o mesmo ID (PRB-111).  
**Nível:** U, C  
**Testes:**
  - `src/cluster/members/tests.rs::a_node_excluded_while_it_synchronizes_is_not_frozen_and_an_active_one_is`
  - `tests/failures.rs::a_node_excluded_while_it_synchronizes_is_not_frozen_and_joins_again`

---


## CNC: Concorrência entre mudanças de membros

### UC-CNC-001

**Caso:** Depois que um nó entra (commit do registro), nenhuma outra entrada, saída ou rebalanceamento é efetivada até ele ficar **pronto**; pedidos de bootstrap e votações de exclusão que chegarem nesse intervalo **esperam**. Só há uma mudança de membros por vez.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::no_other_membership_change_takes_effect_until_the_syncing_node_is_ready`

---

### UC-CNC-002

**Caso:** Enquanto uma votação de exclusão está em andamento (da abertura até o commit do desregistro), um novo pedido de bootstrap fica em espera; só é processado quando a votação termina, com ou sem exclusão efetivada.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node`
  - `tests/sync.rs::no_other_membership_change_takes_effect_until_the_syncing_node_is_ready`

---

### UC-CNC-003

**Caso:** O desregistro voluntário (drain) conta como saída de membro  
**Então:** espera outra mudança em curso e, enquanto corre, bloqueia novos pedidos de bootstrap.  
**Nível:** C  
**Testes:**
  - `tests/drain_cluster.rs::two_nodes_draining_at_once_leave_one_after_the_other`
  - `tests/sync.rs::no_other_membership_change_takes_effect_until_the_syncing_node_is_ready`

---

### UC-CNC-004

**Caso:** Exceção  
**Então:** o **próprio nó que está se sincronizando**: se ele entra em falha, a votação do desregistro dele é liberada.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_syncing_node_that_fails_is_excluded_by_the_others`

---

### UC-CNC-005

**Caso:** Um nó que cai durante a sincronização de outro só é desregistrado depois que esta termina ou falha.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_falls_while_another_syncs_is_excluded_only_when_the_sync_ends`

---

### UC-CNC-006

**Caso:** Os blocos de um nó em sincronização não mudam no meio da carga (o cluster não aceita outra entrada, saída ou rebalanceamento), e o banco de eventos não traz mudanças da tabela de membros.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::no_other_membership_change_takes_effect_until_the_syncing_node_is_ready`

---

### UC-CNC-007

**Caso:** Um nó que reinicia sem memória (mesmo IP e porta) antes de a votação concluir  
**Então:** o pedido de bootstrap entra na fila e espera; concluída a votação (o nó antigo removido), é processado como registro comum de nó novo, sem tratamento especial pelo endereço repetido.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_node_that_restarts_with_the_same_address_waits_for_the_vote_and_joins_as_a_new_node`
  - `tests/failures.rs::a_node_that_restarts_before_the_fall_is_detected_answers_wrong_node_and_is_replaced`

---

### UC-CNC-009

**Caso:** Duas mudanças de membros coordenadas por membros diferentes ao mesmo tempo sempre têm um vencedor  
**Então:** a de menor `operationId` (a mais antiga) vence; quem coordena uma mudança e recebe o registro de uma mais antiga descarta a sua e aceita a outra; o coordenador deslocado desfaz o que registrou, espera um tempo sorteado e recomeça (o ingresso, sem desistir antes de 60 s, o prazo do ingresso); o vencedor repete o `409` dos pares até `write.commit.timeout`. Um registro mantido por participante nunca é deslocado (D94).  
**Nível:** U, C  
**Testes:**
  - `src/cluster/members/tests.rs::a_coordinator_yields_to_an_older_registration_and_never_to_a_newer_one`
  - `src/cluster/members/tests.rs::a_registration_held_for_another_coordinator_is_never_displaced`
  - `tests/sync.rs::two_joins_coordinated_by_different_members_have_a_winner_and_neither_fails`

---

### UC-CNC-010

**Caso:** A regra do cruzamento (a mais antiga vence; quem coordena cede a uma mais antiga e nunca a uma mais nova) vale para qualquer par de mudanças de membros, não só dois ingressos  
**Então:** uma exclusão que se cruza com um ingresso segue a mesma regra nos dois sentidos (D94).  
**Nível:** C  
**Testes:**
  - `src/cluster/members/tests.rs::an_exclusion_and_an_entry_that_cross_follow_the_same_rule_in_both_directions`

---

### UC-CNC-013

**Caso:** O membro que **perdeu o commit de uma saída** (a exclusão por votação ou o drain) aplica a mudança quando o canal a entrega  
**Então:** o quadro `membership` leva a mudança e a versão da tabela, e o receptor a aplica sem depender da pendente. A tabela dele fica igual à dos outros, o nó sai do anel e entra em freezing (se foi exclusão). O registro pendente da mesma operação some, e o commit tardio é inofensivo.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/members/tests.rs::a_change_told_by_the_channel_is_applied_without_the_pending_one_and_the_late_commit_is_harmless`
  - `src/cluster/members/tests.rs::a_change_told_by_the_channel_clears_the_pending_one_it_stands_for`
  - `src/cluster/members/tests.rs::a_change_already_applied_or_older_is_ignored`
  - `src/cluster/members/tests.rs::the_freezing_of_a_node_learned_by_the_membership_frame_counts_from_the_instant_it_was_learned`
  - `tests/freezing.rs::a_member_that_missed_the_exclusion_commit_learns_the_freezing_from_the_channel`

---

### UC-CNC-014

**Caso:** O membro que **perdeu o commit de uma entrada** também a recebe pelo canal  
**Então:** o ingresso não se desfaz e o outro membro não fica para trás da tabela mesmo com o commit perdido.  
**Nível:** C  
**Testes:**
  - `src/cluster/members/tests.rs::a_change_told_by_the_channel_is_applied_without_the_pending_one_and_the_late_commit_is_harmless`
  - `tests/cluster.rs::a_commit_that_does_not_arrive_does_not_undo_the_join`
  - `tests/conditions.rs::a_delayed_commit_does_not_leave_the_tables_divergent_because_the_channel_carries_the_change`

---

### UC-CNC-015

**Caso:** Cada nó aplica só a versão **seguinte** à da sua tabela  
**Então:** uma versão igual ou menor é ignorada, uma adiante fica guardada (até 64, as mais próximas) até as anteriores chegarem, e uma mudança que não cabe na tabela (remover quem não é membro) é descartada. Chegar de filas de nós diferentes, fora de ordem, não muda o resultado.  
**Nível:** U  
**Testes:**
  - `src/cluster/members/tests.rs::a_change_ahead_of_the_next_version_waits_for_the_ones_before_it`
  - `src/cluster/members/tests.rs::a_change_that_does_not_fit_the_table_is_dropped_and_the_held_ones_are_bounded`
  - `tests/channel.rs::membership_changes_from_two_peers_arriving_out_of_order_apply_in_version_order`
  - `tests/channel.rs::a_membership_frame_that_removes_the_receiving_node_is_ignored`

---

### UC-CNC-016

**Caso:** Um participante que perdeu uma mudança de membros faz o commit da seguinte sobre a tabela antiga: a mesma versão, outros membros  
**Então:** o quadro de uma mudança numa versão que a tabela já tem e que o nó nunca aplicou, ou o de uma mudança que não cabe na tabela, mostra a divergência (`taba.members.diverged`); o nó pede a tabela aos membros e instala a de versão mais alta que tenha ao menos a do quadro (`taba.members.repaired`). Os quadros das mudanças anteriores à tabela que o nó recebeu inteira (no ingresso) não são divergência ([D244](30-decisoes.md))  
**Nível:** U, C  
**Testes:**
  - `src/cluster/members/tests.rs::a_participant_that_missed_a_change_commits_the_next_over_its_old_table_and_the_frames_reveal_it`
  - `src/cluster/members/tests.rs::the_frames_of_changes_older_than_the_installed_table_are_not_a_divergence`
  - `tests/channel.rs::a_node_whose_table_diverged_takes_the_peers_table_when_a_frame_shows_it`

---


## SIN: Sincronização distribuída de blocos

### UC-SIN-001

**Caso:** A sincronização é **escopada aos blocos afetados**  
**Então:** o restante do cluster continua operando, sem bloqueio global.  
**Nível:** C  
**Testes:**
  - `src/core/ring/tests.rs::the_ranges_of_the_blocks_cover_every_position_exactly_once`
  - `src/core/ring/tests.rs::a_node_syncs_only_the_blocks_it_is_responsible_for`
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-SIN-002

**Caso:** O nó novo pede a **todos os nós responsáveis** pelo bloco a lista de IDs (`GET /cluster/blocks/{id}/ids`, NDJSON ordenado por ID).  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/blocks.rs::the_ids_of_a_block_come_from_memory_and_disk_in_order`
  - `src/storage/messages/tests.rs::the_rows_of_a_block_come_by_position_in_id_order_with_range_and_limit`
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`
  - `tests/sync.rs::the_block_routes_list_ids_in_order_and_serve_ranges_and_single_messages`

---

### UC-SIN-003

**Caso:** Uma mensagem já confirmada (ack) antes da listagem não aparece em nenhuma lista e **não é caso especial**  
**Então:** não há tombstone permanente.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::the_block_routes_list_ids_in_order_and_serve_ranges_and_single_messages`

---

### UC-SIN-004

**Caso:** Consolida as listas pela **união** (não a interseção  
**Então:** uma réplica pode ter recebido uma mensagem que outra não), por *merge* ordenado dos streams, sem materializar todas as listas em memória.  
**Nível:** U, C  
**Testes:**
  - `tests/sync.rs::the_block_routes_list_ids_in_order_and_serve_ranges_and_single_messages`
  - `tests/sync.rs::the_load_is_the_union_of_the_lists_of_the_sources_not_their_intersection`

---

### UC-SIN-005

**Caso:** Divide a lista unida em faixas e **balanceia** as chamadas `GET /cluster/blocks/{id}/messages?from=&to=` entre os nós de origem (sem concentrar a carga num só); o que faltar numa faixa é buscado em outro nó; a rota de ID único é o último recurso; um stream cortado é retomado pelo último ID lido.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/blocks.rs::block_messages_carry_the_body_and_stop_at_the_item_and_byte_ceilings`
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`
  - `tests/sync.rs::the_load_is_the_union_of_the_lists_of_the_sources_not_their_intersection`

---

### UC-SIN-006

**Caso:** As linhas dos streams (tópicos e mensagens) são aplicadas **direto no armazenamento final** do nó, em lotes, sem gravar duas vezes (a carga não passa pelo banco de eventos).  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/blocks.rs::the_ids_of_a_block_come_from_memory_and_disk_in_order`
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-SIN-007

**Caso:** A sincronização aplica a mensagem com o arquivo e a linha no banco do tópico, e uma mensagem de tópico ainda desconhecido espera os tópicos (a carga de tópicos vem antes).  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/blocks.rs::the_ids_of_a_block_come_from_memory_and_disk_in_order`
  - `src/engine/messages/tests/blocks.rs::loading_skips_what_expired_and_what_the_node_already_has_and_notes_unknown_topics`
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`
  - `tests/sync.rs::a_message_of_a_topic_created_after_the_topic_load_waits_for_the_definition`

---

### UC-SIN-008

**Caso:** A mensagem já vencida por `ttl` é descartada na sincronização, em vez de copiada.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/blocks.rs::loading_skips_what_expired_and_what_the_node_already_has_and_notes_unknown_topics`

---

### UC-SIN-009

**Caso:** `GET /cluster/blocks/{id}/messages/{messageId}`  
**Então:** `200` `MessageRecord`, ou `404` `message.not-found`.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/blocks.rs::block_messages_carry_the_body_and_stop_at_the_item_and_byte_ceilings`
  - `tests/sync.rs::the_block_routes_list_ids_in_order_and_serve_ranges_and_single_messages`

---

### UC-SIN-010

**Caso:** Durante a sincronização o nó já consta na tabela e continua recebendo o protocolo normal, mas **não processa** os eventos  
**Então:** grava cada um no banco SQLite local `${storage.dir}/_sync/sync.db` (tabela `events`, número de sequência crescente) na ordem de chegada. Os eventos são registro, commit e rollback de tópicos, de tokens, de mensagens, de invisibilidade e de acks.  
**Nível:** C  
**Testes:**
  - `src/storage/synclog/tests.rs::events_are_kept_in_arrival_order_and_read_oldest_first`
  - `src/storage/synclog/tests.rs::the_database_lives_in_the_sync_folder_and_goes_away_with_discard`
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-011

**Caso:** O nó **confirma o registro depois de gravar o evento** no banco (e por isso conta para o quórum normalmente). A gravação passa por uma thread única.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-012

**Caso:** Processamento em sequência  
**Então:** carga de tópicos e tokens, carga de blocos, processamento do banco de eventos, verificação final e troca para o modo normal.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`
  - `tests/sync.rs::a_message_of_a_topic_created_after_the_topic_load_waits_for_the_definition`

---

### UC-SIN-013

**Caso:** Processamento do banco de eventos **por cima** da carga  
**Então:** lê sempre a linha mais antiga, aplica o evento e **apaga a linha**, até esvaziar; não há posição guardada.  
**Nível:** U, C  
**Testes:**
  - `src/storage/synclog/tests.rs::events_are_kept_in_arrival_order_and_read_oldest_first`
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-014

**Caso:** O processamento é idempotente e o evento vence a carga  
**Então:** criar o que existe pelo `id`, gravar o mesmo `invisibleUntil`, apagar o que não existe não muda nada; um ack ou remoção no banco apaga o que a carga trouxe velho.  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/blocks.rs::loading_skips_what_expired_and_what_the_node_already_has_and_notes_unknown_topics`
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-015

**Caso:** Novos eventos continuam chegando ao banco enquanto ele é processado.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-016

**Caso:** **Verificação final:** com a tabela de eventos quase vazia, o nó repete as listagens só para o que pretende manter e descarta o que já não aparece em nenhum nó de origem (cobre um ack cujo pedido nunca chegou ao nó).  
**Nível:** C  
**Testes:**
  - `src/storage/synclog/tests.rs::the_ids_of_the_load_are_kept_by_block`
  - `tests/sync.rs::the_final_check_drops_what_the_load_brought_and_no_source_lists_anymore`

---

### UC-SIN-017

**Caso:** **Troca para o modo normal (*cutover*):** quando a tabela `events` fica vazia, sob o mesmo controle que a recepção usa para decidir o destino de cada evento (nenhum evento cai entre os dois modos), o nó passa a processar em tempo real e nada mais é gravado no banco; o `sync.db` é descartado e o nó fica íntegro.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-018

**Caso:** Um ack que chega durante a sincronização não "ressuscita" a mensagem  
**Então:** o evento é aplicado por cima da carga e a mensagem some.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::events_that_arrive_during_the_sync_are_logged_and_replayed_over_the_load`

---

### UC-SIN-019

**Caso:** Pronto  
**Então:** cargas aplicadas, banco de eventos processado e descartado, verificação final feita. O nó reconstrói as listas de prontos e de invisíveis dos blocos de que é primário, recebe o instantâneo do canal, assume as filas voláteis e `/health/ready` responde `200`. Até lá não coordena nem entrega, e as chamadas de cliente são repassadas.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_new_node_loads_its_blocks_but_does_not_deliver_until_it_is_ready`

---

### UC-SIN-020

**Caso:** **Falha da sincronização:** disco cheio ou com falha, banco de eventos acima de `cluster.sync.log.max-bytes`, ou banco local corrompido  
**Então:** o nó entra em falha e sinaliza ao cluster. Sem nó de origem para uma carga, tenta de novo e, esgotado `cluster.sync.timeout`, cai no mesmo caminho.  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_syncing_node_that_fails_is_excluded_by_the_others`
  - `tests/sync.rs::a_node_with_no_source_for_a_load_fails_after_the_timeout`
  - `tests/sync.rs::a_node_whose_join_commit_reaches_the_sources_late_waits_for_them_and_stays_in`

---

### UC-SIN-021

**Caso:** Limpeza dos nós que perderam o bloco  
**Então:** ver UC-ARM-022 e UC-ARM-023.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/blocks.rs::copies_of_blocks_the_node_no_longer_serves_are_forgotten_and_the_rest_stay`
  - `tests/sync.rs::a_node_that_lost_a_block_keeps_its_messages_until_the_whole_cluster_is_ready`

---

### UC-SIN-022

**Caso:** Na FIFO, as publicações de um grupo cujo primário está sincronizando respondem `503` (UC-FIF-029); a sincronização leva as linhas com `deleteAt` sem rota nova.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::the_ack_line_lives_in_every_node_and_a_new_primary_only_coordinates_once_ready`

---

### UC-SIN-023

**Caso:** Métricas  
**Então:** `taba.sync.blocks.active`, `duration`, `ids.listed`, `messages.pulled` por `peer`, `bytes`, `log.events`, `log.bytes`, `phase` (`topics`, `blocks`, `replay`, `verification`, `ready`) e `failures` por `reason`. Logs de início e fim da sincronização de bloco (`info`).  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_node_with_no_source_for_a_load_fails_after_the_timeout`

---

### UC-SIN-025

**Caso:** Uma mensagem listada que não pode ser obtida **não é declarada perdida de imediato** (pode ter sido confirmada e apagada enquanto o nó sincronizava)  
**Então:** tenta (1) a faixa em outro nó, (2) a rota de ID único, (3) relista os IDs só dos que falharam.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on`

---

### UC-SIN-026

**Caso:** Se o ID não aparece mais em nenhum nó, foi um ack  
**Então:** o caso é **descartado em silêncio** (sem log, sem registro).  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on`

---

### UC-SIN-027

**Caso:** Só o que continua listado e sem conteúdo em nenhum nó é **perda**  
**Então:** uma linha de log `error` com o nome do tópico, o ID, o bloco e os nós consultados, e um registro na tabela `losses` do nó e dos nós responsáveis pelo bloco (idempotente pela chave).  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on`

---

### UC-SIN-028

**Caso:** A perda **não compromete a saúde** do nó nem interrompe a sincronização, que segue para as demais mensagens. Não há métrica nem condição de saúde.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on`

---

### UC-SIN-029

**Caso:** A janela residual (um ack cujo pedido nunca chegou ao nó nem ao banco de eventos, por ter sido calculado antes de ele assumir a posição no anel) é tratada como o mesmo tipo de exceção rara  
**Então:** evento observável, não falha de saúde.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::the_final_check_drops_what_the_load_brought_and_no_source_lists_anymore`

---

### UC-SIN-030

**Caso:** O nó que as origens ainda não conhecem (elas respondem `cluster.not-member` até o commit do ingresso chegar) espera `write.retry.backoff` e lista o bloco de novo, até `cluster.sync.timeout`; se alguma origem atende, a sincronização segue com ela. Esgotado o prazo sem nenhuma origem, a sincronização falha com `no-source` e o nó vai a `failed` (D105).  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_node_with_no_source_for_a_load_fails_after_the_timeout`
  - `tests/sync.rs::a_node_whose_join_commit_reaches_the_sources_late_waits_for_them_and_stays_in`

---

### UC-SIN-031

**Caso:** Um nó que entra copia, bloco a bloco, o log de excluídos de cada origem (`GET /cluster/blocks/{id}/excluded`) e passa a gravar **a partir de quando as origens gravam** (a mais recente das datas de início delas, lida no `NodeStatus`), não a partir do instante em que entrou  
**Então:** o `id` morto nas origens também está morto no log do nó novo, e a data de início dele é a das origens; se uma origem não manda o log ou a data (versão anterior, falha), o nó mantém a própria data, que é a conservadora. Só a primeira sincronização de um disco herda; depois a data só avança.  
**Nível:** C e U  
**Testes:**
  - `tests/excluded_log.rs::a_new_node_copies_the_log_of_its_sources_and_inherits_their_start`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-SIN-032

**Caso:** O cluster tem uma **data de corte do log de excluídos**: a mais recente das datas de início entre os membros ativos  
**Então:** a data aparece em `summary.excludedCutoff` do `GET /health/cluster`; antes dela, o log de algum membro pode não ter a exclusão, e a retomada não deve tratá-la como garantida.  
**Nível:** C  
**Testes:**
  - `tests/excluded_log.rs::the_cluster_cut_off_is_the_latest_start_among_the_active_members`

---

### UC-SIN-033

**Caso:** Um prune (`DELETE /topics/{topic}/messages`) chega a um nó que está sincronizando  
**Então:** o nó aceita e esvazia o que tem, guarda o tópico e o `pruneId`, e ao fim da sincronização remove de novo as mensagens de um milissegundo anterior ao do prune, que os blocos e os eventos aplicados teriam trazido de volta; o prune responde `200` e o que foi publicado depois dele fica (evento `taba.sync.prune_applied`, PRB-058)  
**Nível:** C  
**Testes:**
  - `tests/failures.rs::a_prune_during_a_synchronization_succeeds_and_nothing_from_before_it_comes_back`

---


## STR: Streams NDJSON entre nós

### UC-STR-001

**Caso:** `Content-Type: application/x-ndjson`, um objeto JSON por linha; emissor e receptor trabalham com um buffer por linha, sem montar a resposta inteira em memória.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/protocol/tests.rs::a_stream_ends_with_the_end_line_and_without_it_the_chunk_is_a_failure`

---

### UC-STR-002

**Caso:** A ordem é por **ID ascendente** (GUID v7 comparado como texto na forma canônica em minúsculas).  
**Nível:** U  
**Testes:**
  - `src/cluster/replication/definitions/tests.rs::the_definition_streams_list_by_ascending_id_and_not_by_name`
  - `src/engine/messages/tests/blocks.rs::the_block_streams_come_in_ascending_id_order_whatever_the_order_of_arrival`

---

### UC-STR-003

**Caso:** `from` e `to` (ambos inclusivos e opcionais) delimitam a faixa; `limit` opcional reduz o teto de itens.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/protocol/dto_tests.rs::the_stream_query_carries_from_to_and_limit_and_all_three_are_optional`
  - `src/cluster/replication/definitions/tests.rs::from_is_inclusive_and_limit_lowers_the_ceiling_of_the_definition_streams`
  - `src/engine/messages/tests/blocks.rs::from_and_to_are_inclusive_and_limit_lowers_the_ceiling_of_the_block_streams`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C.

---

### UC-STR-004

**Caso:** O stream termina com a linha `StreamEnd` (`end: true`, `count`, `last`, `hasMore`); sem essa linha o trecho é considerado **falho**, mesmo que a conexão tenha fechado limpa.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/protocol/tests.rs::a_stream_ends_with_the_end_line_and_without_it_the_chunk_is_a_failure`

---

### UC-STR-006

**Caso:** Retomada depois de um corte ou de `hasMore`  
**Então:** o receptor repete com `from=<último ID lido>`; o emissor devolve de novo essa linha e o receptor a **ignora** (aplicação idempotente por ID). Sem token nem estado no servidor.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/protocol/dto_tests.rs::a_stretch_names_the_last_id_to_resume_from_and_the_resumption_asks_for_it_again`
  - `src/engine/messages/tests/blocks.rs::resuming_from_the_last_id_repeats_that_line_and_the_receiver_ignores_it`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C.

---

### UC-STR-011

**Caso:** Linhas de cada rota  
**Então:** `TopicDefinition`, `TokenRecord`, `{id, kind, key, version}` (lápides), `{id, topic}` (e `deleteAt` na FIFO) dos IDs do bloco, `{id, topic, position, atMs}` dos excluídos, `{id, topic}` das perdas e `MessageRecord` (sem `body` e com `deleteAt` na FIFO com exclusão lógica).  
**Nível:** U  
**Testes:**
  - `src/cluster/replication/definitions/tests.rs::the_topic_and_token_lines_are_the_record_plus_the_version_this_node_applied`
**Observação:** Só as linhas de definição e de token estão cobertas; as de lápide, IDs do bloco, excluídos e perdas ainda não têm teste unitário.

---

### UC-STR-012

**Caso:** O `MessageRecord` entre nós só tem duas formas de `body`  
**Então:** JSON nativo (`application/json`, `*/*+json`) ou base64 com `bodyEncoding: "base64"` (texto também vai em base64).  
**Nível:** U  
**Testes:**
  - `src/cluster/protocol/tests.rs::a_json_body_goes_native_and_the_rest_goes_in_base64`

---


## RTN: Retorno de nó excluído e recuperação de perdas

### UC-RTN-001

**Caso:** Um nó desregistrado por falha do canal que volta consulta **todos** os nós que consegue alcançar (`GET /cluster/message-loss`, NDJSON) e une as respostas (cada nó responde com a sua tabela `losses`). Essas rotas aceitam chamadas de um nó que ainda não é membro.  
**Nível:** C  
**Testes:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::a_node_that_left_by_drain_recovers_the_lost_messages_before_it_returns_as_a_new_node`
  - `tests/recovery.rs::the_loss_routes_take_a_caller_that_is_not_a_member_for_the_list_and_the_recovery_only`

---

### UC-RTN-002

**Caso:** Para cada par (tópico, ID), o nó procura a mensagem localmente  
**Então:** no disco (`${topic}/${id}.body` e o banco do tópico) e, se o processo é o mesmo que ficou fora (sem reinício), também em memória. Num reinício, só o disco conta, e o reinício **passa** por este procedimento: o processo novo põe de lado o disco da vida anterior e entra; depois de ativo, em segundo plano, consulta a lista de perdas dos membros que a listagem de entrada trouxe e devolve ao responsável o que esse disco tem delas (D111).  
**Nível:** C  
**Testes:**
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::a_process_that_restarts_hands_back_the_lost_messages_its_old_disk_has`

---

### UC-RTN-003

**Caso:** Para cada mensagem encontrada, o nó a envia ao responsável pelo bloco por `POST /cluster/messages/recover`; quem recebe grava **direto nos nós responsáveis**, idempotente pelo ID, sem as duas fases (nem registro pendente nem rollback), e confirma a linha quando `write.quorum` nós gravaram.  
**Nível:** C  
**Testes:**
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `src/cluster/protocol/tests.rs::the_recover_body_is_a_stream_with_a_mandatory_last_line`
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::a_node_that_left_by_drain_recovers_the_lost_messages_before_it_returns_as_a_new_node`
  - `tests/recovery.rs::resending_a_recover_batch_ignores_what_was_already_applied`

---

### UC-RTN-004

**Caso:** Vai o corpo e o `deliveryCount`; a invisibilidade é **zerada** e a mensagem volta a ficar pronta para entrega.  
**Nível:** C  
**Testes:**
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`

---

### UC-RTN-005

**Caso:** Baixa do registro  
**Então:** o nó que aceita a mensagem apaga o par da sua tabela `losses` e avisa os demais (melhor esforço), para um segundo nó que volte com a mesma mensagem não a reenviar depois de ela já ter sido entregue e confirmada.  
**Nível:** C  
**Testes:**
  - `src/storage/losses/tests.rs::a_loss_is_removed_by_the_recovery_and_expires_by_age`
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`

---

### UC-RTN-006

**Caso:** Quarentena  
**Então:** enquanto a recuperação não termina, o nó **não apaga** os dados antigos. Se algum nó não respondeu à consulta, tenta de novo a cada `cluster.bootstrap.retry.interval`, até `cluster.recovery.timeout`; só então segue.  
**Nível:** C  
**Testes:**
  - `tests/recovery.rs::the_node_keeps_its_old_data_while_a_node_does_not_answer_the_loss_query`
  - `tests/recovery.rs::when_the_recovery_timeout_runs_out_the_node_goes_on_with_the_lists_it_has`

---

### UC-RTN-007

**Caso:** Concluída a recuperação (ou esgotado o prazo), o nó limpa seu estado local e inicia um **novo registro do zero**, o bootstrap completo, como nó novo e com nova posição no anel. O freezing só atrasa este passo.  
**Nível:** C  
**Testes:**
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::when_the_recovery_timeout_runs_out_the_node_goes_on_with_the_lists_it_has`

---

### UC-RTN-008

**Caso:** Tabela `losses`  
**Então:** chave (`topic`, `id`), campos `block` e `detected_at`; o nó que detecta grava e envia também aos nós responsáveis pelo bloco (a informação sobrevive à queda do detector); os registros expiram depois de `cluster.message-loss.ttl`.  
**Nível:** U, C  
**Testes:**
  - `src/storage/losses/tests.rs::a_loss_is_keyed_by_topic_and_id_and_listed_by_id`
  - `src/storage/losses/tests.rs::a_loss_is_removed_by_the_recovery_and_expires_by_age`
  - `tests/recovery.rs::the_loss_routes_take_a_caller_that_is_not_a_member_for_the_list_and_the_recovery_only`

---

### UC-RTN-009

**Caso:** Mensagens já aplicadas num reenvio do `recover` são ignoradas (`taba.recover.messages` com `outcome` `sent`, `applied`, `skipped`).  
**Nível:** C  
**Testes:**
  - `src/cluster/protocol/tests.rs::the_recover_body_is_a_stream_with_a_mandatory_last_line`
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::resending_a_recover_batch_ignores_what_was_already_applied`

---

### UC-RTN-010

**Caso:** O estado do nó durante a volta é `returning` (`taba.node.state`, `/health/ready` com `reason: returning`); registro em log das mensagens recuperadas (`info`).  
**Nível:** C  
**Testes:**
  - `tests/recovery.rs::an_excluded_node_sends_back_the_lost_messages_it_still_has_and_then_rejoins`
  - `tests/recovery.rs::the_node_keeps_its_old_data_while_a_node_does_not_answer_the_loss_query`

---

### UC-RTN-012

**Caso:** `GET /cluster/message-loss` e `POST /cluster/messages/recover` aceitam quem ainda não é membro; `POST /cluster/message-loss` (registro) e `DELETE /cluster/message-loss/{topic}/{id}` (baixa) só aceitam membros (`403 cluster.not-member`). Registro e baixa são idempotentes (`changed`), e o registro expira depois de `cluster.message-loss.ttl`.  
**Nível:** C  
**Testes:**
  - `tests/recovery.rs::the_loss_routes_take_a_caller_that_is_not_a_member_for_the_list_and_the_recovery_only`

---

### UC-RTN-013

**Caso:** O nó que saiu da tabela (drain) não faz a limpeza dos blocos que perdeu  
**Então:** as réplicas que ele guarda ficam para a recuperação procurar quando voltar.  
**Nível:** C  
**Testes:**
  - `tests/recovery.rs::a_node_that_left_by_drain_recovers_the_lost_messages_before_it_returns_as_a_new_node`

---

### UC-RTN-014

**Caso:** O reinício do processo **não espera** a recuperação para entrar  
**Então:** o nó põe de lado o disco da vida anterior (`${storage.dir}/_lives/<ID antigo>`), entra com o disco vazio e fica `active` assim que a sincronização acaba, mesmo que um membro da listagem não responda (PRB-048).  
**Nível:** C  
**Testes:**
  - `src/storage/messages/tests.rs::the_old_disk_is_set_aside_and_the_node_goes_on_with_an_empty_one`
  - `tests/recovery.rs::a_restarted_process_joins_without_waiting_and_recovers_its_old_disk_afterwards`

---

### UC-RTN-015

**Caso:** Depois de ativo, o nó que reiniciou recupera em segundo plano  
**Então:** consulta a lista de perdas, devolve ao responsável o que o disco da vida anterior tem delas e **mantém** a pasta da vida (ela só é apagada no fim da restauração, [07-cluster.md](07-cluster.md), seção 10.8; a pasta `_previous-life`, de disco sem manifesto, é apagada). O membro que estava mudo é chamado de novo a cada `cluster.bootstrap.retry.interval`, até `cluster.recovery.timeout` (5 min, D110); esgotado, o nó segue com as listas que tem.  
**Nível:** C  
**Testes:**
  - `tests/recovery.rs::a_restarted_process_joins_without_waiting_and_recovers_its_old_disk_afterwards`
  - `tests/recovery.rs::the_recovery_of_a_restarted_process_ends_at_the_timeout_even_if_a_node_stays_mute`

---

### UC-RTN-026

**Caso:** Uma vida **dentro da janela** do log (o `last_seen` dela é posterior à data de corte do cluster mais a folga) tem **todas** as mensagens enviadas ao **novo primário** do bloco, com o ID original, sem que nenhum nó tenha declarado perda; o que o primário já tem (`Existing`) é pulado
**Então:** o primário ativa pelo caminho de `recover` (grava e replica com o quórum); o `deliveryCount` fica, a invisibilidade e o recibo são zerados; o que o primário confirma sai da pasta da vida, e uma nova passada não reenvia nada. O log de excluídos da vida entra no do nó, e a data de início do log recua quando os intervalos se encontram sem buraco. Uma vida fora da janela segue o caminho da lista de perdas (UC-RTN-018).
**Nível:** C
**Testes:**
  - `tests/restore_lives.rs::a_life_inside_the_window_is_sent_whole_to_the_new_primary_with_its_original_id`
  - `src/engine/messages/tests/lives.rs::the_log_of_a_life_is_added_to_the_nodes_and_the_start_goes_back_only_if_they_meet`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `src/cluster/protocol/tests.rs::the_restore_and_dead_routes_refuse_a_wrong_media_type_and_an_unknown_parameter`

---

### UC-RTN-027

**Caso:** Mensagem de um tópico **excluído**, ou **recriado com outro `topicId`** (o da vida fica registrado junto do tópico, na pasta)
**Então:** o primário a descarta sem consultar mortos; o que foi descartado conta como resolvido, e sai da pasta da vida. Uma pasta de antes do registro não prova a recriação, e o tópico conta como o mesmo.
**Nível:** C
**Testes:**
  - `tests/restore_lives.rs::messages_of_a_deleted_or_recreated_topic_are_discarded_without_asking_the_dead`
  - `src/engine/messages/tests/lives.rs::the_topic_of_a_message_of_a_life_is_the_same_gone_or_recreated`
  - `src/storage/messages/tests.rs::the_folder_of_a_topic_records_the_topic_id_it_was_created_for_and_keeps_it`

---

### UC-RTN-028

**Caso:** O `id` consta no **log de excluídos** do primário, ou no de **qualquer outro nó presente** (a consulta vai em lote, por tópico, a todos os presentes, não só aos donos do bloco)
**Então:** a mensagem é descartada; o log dos outros responde por `POST /cluster/topics/{topic}/messages/dead`. Cada dono lê o próprio log de novo sob a mesma trava do tópico em que grava, então uma cópia confirmada depois da conferência (a cópia da mesma mensagem de outra vida) não é gravada de novo (`Dead`). Os logs das vidas entram no log do nó antes de ele enviar a primeira mensagem de qualquer uma delas e antes de ele dizer `logsReady` aos outros: uma vida mais nova pode ter o ack de uma mensagem que uma vida mais antiga guarda.
**Nível:** C
**Testes:**
  - `tests/restore_lives.rs::the_new_primary_discards_what_its_own_log_or_the_log_of_any_present_node_says_is_dead`
  - `tests/restore_lives.rs::the_log_of_a_newer_life_is_in_before_the_messages_of_an_older_one_are_sent`
  - `tests/restore_lives.rs::a_node_tells_its_lives_logs_are_in_only_when_its_answer_to_the_dead_has_them`
  - `src/engine/messages/tests/lives.rs::the_node_tells_which_ids_its_log_of_excluded_messages_has`
  - `src/engine/messages/tests/lives.rs::a_copy_of_a_message_acknowledged_after_the_check_of_the_dead_is_not_stored_again`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`
  - `src/cluster/protocol/tests.rs::the_restore_and_dead_routes_refuse_a_wrong_media_type_and_an_unknown_parameter`

---

### UC-RTN-029

**Caso:** Com o backup em S3, o **diário** do tópico registra a remoção do `id`; ou o S3 está inacessível
**Então:** a remoção no diário descarta a mensagem (o diário é lido uma vez por tópico, com cache curto); S3 inacessível é evidência ausente: o primário decide com o log local e o dos outros nós e registra um aviso.
**Nível:** C
**Testes:**
  - `tests/restore_lives.rs::the_journal_in_s3_discards_what_it_removed_and_a_silent_s3_only_leaves_a_warning`

---

### UC-RTN-030

**Caso:** **Recebimento durável**: o primário grava a mensagem restaurada **em disco**, em todos os donos, e só confirma com o quórum
**Então:** só o que o primário confirmou é marcado como enviado (sai da pasta da vida); o que ele não confirmou fica na pasta e é reenviado até o prazo de `cluster.recovery.timeout`; depois de confirmado, nada é reenviado.
**Nível:** C
**Testes:**
  - `tests/restore_lives.rs::a_restored_message_is_on_the_disk_of_every_owner_even_with_memory_to_spare`
  - `tests/restore_lives.rs::a_batch_the_primary_did_not_confirm_stays_in_the_life_and_is_sent_again`

---

### UC-RTN-031

**Caso:** **Votação** do fim da restauração: quando **todos os nós presentes** avisaram que terminaram de enviar suas vidas, o coordenador (o nó de menor ID) fecha a votação
**Então:** o status do cluster vira **restaurado do disco**; só então as filas FIFO são liberadas e as pastas das vidas apagadas (a pasta cujas mensagens os primários não confirmaram por inteiro fica para a próxima partida).
**Nível:** C
**Testes:**
  - `tests/restore_vote.rs::the_cluster_waits_for_the_expected_nodes_then_the_vote_restores_it_and_releases_the_fifo`
  - `src/cluster/restore/tests.rs::the_coordinator_is_the_lowest_id_and_the_vote_needs_every_present_node`
  - `src/cluster/restore/tests.rs::the_status_goes_from_unknown_to_restoring_to_restored_and_remembers_force_and_missing`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-RTN-032

**Caso:** A restauração das mensagens antigas **espera os nós esperados** (os membros da maior tabela antiga) e, passado `G`, segue com um aviso e os nós presentes; no **modo estrito** fica retida até o operador forçar
**Então:** enquanto a votação não fecha a FIFO fica sem entrega e o cluster mostra `previous-life-pending`; os nós que a restauração ainda espera constam no estado do nó.
**Nível:** C
**Testes:**
  - `tests/restore_vote.rs::the_cluster_waits_for_the_expected_nodes_then_the_vote_restores_it_and_releases_the_fifo`
  - `tests/restore_vote.rs::in_strict_mode_the_restoration_stays_held_after_g_until_the_operator_forces_it`

---

### UC-RTN-033

**Caso:** Nó que volta **depois da liberação**
**Então:** ele entra limpo: o status já é **restaurado do disco**, então suas vidas são restauradas por conta própria, sem votação e sem retenção, e as mensagens FIFO são ativadas em ordem de `id` (a ordem delas em relação às mensagens mais novas do grupo não é garantida); as pastas são apagadas quando os primários confirmaram tudo.
**Nível:** C
**Testes:**
  - `tests/restore_vote.rs::a_node_that_comes_back_after_the_release_restores_its_lives_on_its_own_and_holds_nothing`

---

### UC-RTN-034

**Caso:** As **filas comuns** durante a restauração
**Então:** recebem e entregam assim que as definições estão distribuídas; as mensagens antigas entram depois, quando a restauração começa.
**Nível:** C
**Testes:**
  - `tests/restore_vote.rs::the_cluster_waits_for_the_expected_nodes_then_the_vote_restores_it_and_releases_the_fifo`

---

### UC-RTN-035

**Caso:** O operador **força** a restauração (`POST /cluster/restore/force`, espalhada para todos os nós)
**Então:** o status muda para restaurado do disco em todo nó presente, a FIFO retida é liberada e uma restauração retida pelo modo estrito segue com os nós presentes; serve também ao cluster travado pela perda de dois nós.
**Nível:** C
**Testes:**
  - `tests/restore_vote.rs::in_strict_mode_the_restoration_stays_held_after_g_until_the_operator_forces_it`
  - `src/cluster/protocol/tests.rs::every_request_survives_the_trip_to_http_and_back`

---

### UC-RTN-036

**Caso:** Todos os nós de um cluster que caiu **voltam juntos**, com os discos, e **nenhum responde** ao endereço de entrada (nenhum é o `cluster.first-node`)
**Então:** cada nó tenta os nós da tabela da vida anterior (pelos IPs do manifesto); passado `cluster.restore.cold-start.wait`, o de **menor ID antigo** entre os que estão vivos parte sozinho e **assume o disco**, e os outros entram nele. As mensagens das vidas são restauradas, o status vira restaurado do disco em todos e as pastas das vidas são apagadas.
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::every_node_comes_back_at_once_and_the_one_with_the_lowest_old_id_starts_the_cluster`

---

### UC-RTN-037

**Caso:** O endereço de entrada não responde, mas há nós de pé
**Então:** o nó que volta acha o cluster pela **tabela de IPs da vida anterior** (do manifesto): o que responde com uma tabela é o cluster em que ele entra.
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::a_restarted_node_finds_the_cluster_through_the_old_table_when_the_entry_address_is_dead`
  - `tests/cold_start.rs::every_node_comes_back_at_once_and_the_one_with_the_lowest_old_id_starts_the_cluster`

---

### UC-RTN-038

**Caso:** Um nó **sem vida anterior** e sem `cluster.first-node`
**Então:** nunca parte sozinho: a listagem sem resposta continua sendo erro e ele tenta de novo. Só `cluster.first-node` cria um cluster que nunca existiu.
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::a_node_with_no_previous_life_never_starts_alone_without_first_node`

---

### UC-RTN-039

**Caso:** Um nó que **entra** num cluster de pé tem no disco uma definição (tópico, token ou lápide) de **versão maior** que a do cluster, ou que o cluster não conhece
**Então:** antes de apagar o disco o nó guarda as definições e, ao ficar ativo, **oferece** cada uma ao cluster: a maior versão vence (lápide incluída) e o que vence é espalhado aos demais. Um disco mais velho que o cluster não impõe nada.
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::a_node_that_joins_offers_the_definitions_of_its_disk_and_the_highest_version_wins`

---

### UC-RTN-040

**Caso:** Dois grupos de nós subiram sem se falar (cada um assumiu o disco) e se encontram de novo
**Então:** o grupo **menor** (empate: o do menor `nodeId`, D101) perde, **sem apagar nada**: o disco dele vira a pasta de uma vida (`_lives/<ID>`), as definições são oferecidas ao grupo vencedor e o nó refaz o join **com ID novo**. O que o grupo perdedor aceitou enquanto esteve separado é restaurado e conferido contra os mortos, e a fila (definição) continua no cluster.
**Nível:** C
**Testes:**
  - `tests/regroup.rs::the_smaller_group_that_meets_the_other_one_moves_its_disk_to_a_life_and_joins_with_a_new_id`

---

### UC-RTN-041

**Caso:** O cluster tem menos membros ativos que a tabela da vida anterior
**Então:** cada nó sonda, a cada `cluster.restore.probe.interval`, os IPs antigos que não estão na tabela; a sondagem **termina** quando a tabela completa, e nada fica visível.
**Nível:** C
**Testes:**
  - `tests/regroup.rs::the_probe_ends_when_the_table_completes_and_raises_no_condition`

---

### UC-RTN-042

**Caso:** O tempo da sondagem (`cluster.restore.probe.timeout`) acaba com nós da tabela antiga faltando
**Então:** o log avisa e `GET /health/cluster` mostra `members-missing` (aviso) enquanto a tabela estiver incompleta; o nó que falta entra depois pelo join normal.
**Nível:** C
**Testes:**
  - `tests/regroup.rs::when_the_probe_time_ends_with_nodes_missing_the_members_missing_condition_shows`

---


### UC-RTN-043

**Caso:** Um nó com `replication.factor=1`, sem `cluster.tls.enabled` e sem `cluster.entry-address` (o perfil de um nó)
**Então:** parte sozinho como um cluster de um nó, fica `active`, atende a fila comum e a FIFO (o quórum da FIFO é `min(2, fator)`), e `GET /health/cluster` mostra a condição `reduced-profile`; com `health.single-node-condition=false` ela não aparece.
**Nível:** C
**Testes:**
  - `tests/single_node.rs::a_node_with_factor_one_starts_alone_and_serves_the_plain_and_the_fifo_queue`
  - `tests/single_node.rs::the_reduced_profile_condition_can_be_hidden`
  - `tests/fifo_cluster.rs::auto_create_accepts_fifo_with_any_replication_factor`

---

### UC-RTN-044

**Caso:** `auth.dev-token` com um segredo de pelo menos 32 caracteres, no perfil de um nó
**Então:** a partida cria o token de trabalho `dev` com `admin`, `publish` e `consume` (só o hash é guardado) e liga a autenticação: sem token `401`, com `tb_dev.<segredo>` as rotas respondem, e o segredo não aparece em `GET /tokens`.
**Nível:** C
**Testes:**
  - `tests/single_node.rs::the_dev_token_is_an_admin_work_token_created_at_the_start_and_turns_authentication_on`

---

### UC-RTN-045

**Caso:** Uma mensagem que o nó já tem (`Existing`) chega também na restauração de uma vida, com um `deliveryCount` maior
**Então:** o nó fica com o **maior** dos dois contadores (nunca diminui) e não cria a mensagem de novo; a invisibilidade e o recibo não mudam. Cada dono faz isso com a sua cópia (PRB-062).
**Nível:** U, C
**Testes:**
  - `src/engine/messages/tests/blocks.rs::of_two_copies_the_greater_delivery_count_prevails_and_never_decreases`
  - `tests/restore_lives.rs::a_message_the_primary_already_has_takes_the_greater_delivery_count_of_the_two_copies`

---

### UC-RTN-046

**Caso:** O cluster inteiro cai, e uma mensagem estava **só em memória** em todos os nós
**Então:** ela se perde: nenhum disco a tinha e nenhum nó a devolve depois da retomada; o que grava a memória é o drain (UC-DRN-010).
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::what_was_only_in_memory_on_every_node_is_lost_when_the_whole_cluster_falls`

---

### UC-RTN-047

**Caso:** Uma queda faz o log de excluídos perder as últimas entradas (e o apagamento da mensagem que elas acompanhavam)
**Então:** a mensagem que o consumidor já tinha confirmado volta como pronta e é entregue de novo; é aceito, porque o consumidor é idempotente (*at-least-once*, [07-cluster.md](07-cluster.md), seção 10.10).
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::a_fall_that_loses_the_last_entries_of_the_log_delivers_the_acknowledged_message_again`

---

### UC-RTN-048

**Caso:** As pastas das vidas anteriores crescem (várias vidas, com muitas mensagens grandes)
**Então:** elas não têm um teto próprio: tudo é restaurado e nada é recusado nem descartado pelo tamanho; o disco cheio segue a regra de sempre (erro fatal, o nó vai a `failed`, UC-FAL-028).
**Nível:** I
**Testes:**
  - `tests/messages.rs::the_folders_of_the_previous_lives_have_no_cap_of_their_own`
  - `src/storage/db/tests.rs::a_full_disk_in_the_node_database_fails_the_node_from_any_of_its_tables`

---
### UC-RTN-049

**Caso:** Uma vida cujo `last_seen` é anterior à data de corte do cluster (com a folga) chega a um nó que a guarda
**Então:** ela **não** é restaurada: nada dela é enviado, nenhum nó recebe a mensagem, e ela segue o caminho de hoje (só voltam as perdas listadas); ao fim da passada, que está completa porque não havia o que enviar, a pasta da vida é apagada.
**Nível:** C
**Testes:**
  - `tests/restore_lives.rs::a_life_outside_the_window_is_not_restored_and_its_folder_goes_with_the_end_of_the_pass`

  - `tests/restore_lives.rs::the_folder_of_a_restored_life_is_deleted_even_if_a_file_in_it_is_held_for_a_moment`
---

### UC-RTN-050

**Caso:** O novo primário já tem a mensagem que a vida envia (`Existing`)
**Então:** ela é **pulada**: não é ativada de novo, então a invisibilidade e o recibo do consumidor que a segura ficam como estavam e o `deliveryCount` não diminui; a linha sai da pasta da vida como enviada.
**Nível:** C
**Testes:**
  - `tests/restore_lives.rs::a_message_the_primary_already_has_is_skipped_and_keeps_its_invisibility_and_receipt`

---

### UC-RTN-051

**Caso:** Um nó que volta depois da liberação traz mensagens FIFO de um mesmo grupo na pasta da vida dele, fora de ordem
**Então:** elas são ativadas em ordem de `id`: o consumo (um por grupo de cada vez) as entrega em ordem; a ordem delas em relação às mensagens mais novas do grupo não é garantida.
**Nível:** C
**Testes:**
  - `tests/restore_vote.rs::the_fifo_messages_of_a_node_that_comes_back_are_activated_in_id_order`

---

### UC-RTN-052

**Caso:** O cluster está **travado por perda de dois nós** (a tabela antiga tinha cinco, o modo estrito está ligado e `G` passou)
**Então:** a restauração e a FIFO seguem retidas até o operador **forçar** (`POST /cluster/restore/force`, em qualquer nó): o status muda em todo nó presente, o que estava retido segue, e forçar de novo não muda nada (`wasRestoring=false`).
**Nível:** C
**Testes:**
  - `tests/restore_vote.rs::a_cluster_stuck_by_the_loss_of_two_nodes_is_released_by_force_and_forcing_again_changes_nothing`

---

### UC-RTN-053

**Caso:** **Propriedade no cluster simulado:** três rodadas em que o cluster publica, confirma (ack) parte das mensagens e cai inteiro, e todos os nós voltam
**Então:** nenhuma mensagem confirmada antes da queda é entregue de novo depois do retorno, e o cluster entrega o que sobrou (a propriedade não é vazia). É a contrapartida em cluster do modelo do UC-RTN-021.
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::with_every_node_back_no_message_that_was_confirmed_is_delivered_again_whatever_the_falls`

---
### UC-RTN-054

**Caso:** Uma mensagem já consumida cujo registro de exclusão estava só num nó que não voltou, e a mesma mensagem com todos os nós esperados presentes
**Então:** com o nó ausente, nada é entregue de novo antes de `G`; passado `G`, a restauração segue com os nós presentes e a mensagem volta (a reentrega residual da seção 10.10 do 07-cluster.md, que o consumidor idempotente aceita). Com todos os nós esperados presentes, a restauração não espera `G` e a mensagem que o log de um deles marca como consumida não volta.
**Nível:** C
**Testes:**
  - `tests/restore_vote.rs::a_message_already_consumed_whose_log_is_on_a_node_that_never_came_back_returns_only_after_g`
  - `tests/restore_vote.rs::with_every_expected_node_present_a_message_already_consumed_does_not_wait_for_g_and_does_not_return`

---
### UC-RTN-055

**Caso:** Vários nós se conectam na partida a frio, e o coordenador (o de menor ID antigo) tem o disco mais velho
**Então:** a maior versão de cada definição vence em todos os nós, a definição que só um nó tinha chega ao cluster e as que todos tinham continuam lá.
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::when_several_nodes_connect_the_highest_version_of_each_definition_wins_even_over_the_disk_of_the_coordinator`

---
### UC-RTN-056

**Caso:** Um nó atrasado sobe sozinho, porque nenhum outro responde, e depois chega outro nó com uma versão maior de uma definição
**Então:** o nó que subiu sozinho serve as definições que tem; quando o outro nó responde, a janela termina e a versão maior vence nos dois.
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::a_late_node_that_starts_alone_serves_what_it_has_and_the_higher_version_wins_when_another_answers`

---
### UC-RTN-057

**Caso:** A sondagem dos IPs antigos termina com um nó faltando, e o nó que faltava chega depois
**Então:** a condição `members-missing` aparece no `/health/cluster`; o nó que faltava entra pelo join normal, a tabela completa e a condição some.
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::the_node_that_was_missing_when_the_probe_ended_joins_later_by_the_normal_join_and_the_condition_goes_away`

---
### UC-RTN-058

**Caso:** Uma definição oferecida por um nó que entrou chega a **todo membro da tabela**, não só aos peers que o canal conhece naquele instante
**Então:** além do quadro do canal, o nó envia um `definition-apply` a cada membro (uma mudança decidida por um dono faz o mesmo), então um nó que se registrou milissegundos depois e ainda sincroniza a grava com os eventos e a aplica; quando a espera das respostas termina a tabela é lida de novo, e um membro que entrou nesse meio-tempo também a recebe; o lock da chave é solto antes do envio (doc 36f, "Uma definição oferecida a um nó que ainda estava entrando").
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::an_offered_definition_goes_to_every_member_of_the_table_and_not_only_to_the_peers_the_channel_knows`
  - `tests/cold_start.rs::a_node_that_registers_while_an_offer_is_spreading_also_receives_it`

---
### UC-RTN-016

**Caso:** O que o disco da vida anterior tem e a lista de perdas não pede não volta a ninguém, e o disco novo nunca ressuscita uma mensagem antiga  
**Então:** depois da recuperação só ficam no nó as cópias que a sincronização trouxe.  
**Nível:** C  
**Testes:**
  - `src/storage/messages/tests.rs::the_old_disk_is_set_aside_and_the_node_goes_on_with_an_empty_one`
  - `tests/recovery.rs::a_process_that_restarts_hands_back_the_lost_messages_its_old_disk_has`
  - `tests/recovery.rs::a_restarted_process_joins_without_waiting_and_recovers_its_old_disk_afterwards`

---

### UC-RTN-017

**Caso:** O **primeiro nó** de um cluster novo (`cluster.first-node=true`, listagem sem ninguém) não tem de quem recuperar  
**Então:** um disco **sem manifesto** (versão anterior) é apagado na partida, pelo caminho de sempre, e a pasta `_previous-life` não fica (D111); um disco **com manifesto** vira a pasta da vida (UC-RTN-023) e é restaurado pela partida a frio (UC-RTN-036; [07-cluster.md](07-cluster.md), seção 10.5).  
**Nível:** C  
**Testes:**
  - `tests/recovery.rs::the_first_node_of_a_new_cluster_wipes_the_old_disk_and_keeps_no_previous_life`

---

### UC-RTN-018

**Caso:** Uma **vida** (disco de uma execução anterior) só é restaurada se o `last_seen` dela é **posterior à data de corte do cluster mais a folga de relógio** (`cluster.restore.clock-slack`); sem data de corte conhecida, nenhuma vida é restaurável  
**Então:** a vida fora da janela segue o caminho das perdas listadas (identidade nova, disco descartado); a folga pende para o lado seguro (uma vida perto demais da data não é restaurada).  
**Nível:** U  
**Testes:**
  - `src/cluster/restore/tests.rs::a_life_is_restorable_only_if_seen_after_the_cutoff_plus_the_clock_slack`

---

### UC-RTN-019

**Caso:** O **manifesto** da vida (`manifest.json` na pasta dela) guarda o ID do nó, os membros ativos da tabela com os IPs e a porta, a versão da tabela, o `last_seen` e a marca d'água do maior `id`; é gravado por substituição atômica  
**Então:** ele é lido de volta igual, uma gravação nova (o `last_seen` periódico) substitui a anterior sem deixar arquivo temporário, e uma pasta sem manifesto legível (vida de versão anterior) não é uma vida restaurável.  
**Nível:** U  
**Testes:**
  - `src/cluster/restore/tests.rs::the_manifest_is_written_atomically_and_read_back`
  - `src/cluster/restore/tests.rs::a_folder_without_a_readable_manifest_is_not_a_life`

---

### UC-RTN-020

**Caso:** A restauração das mensagens antigas espera os **nós esperados** (os membros ativos da **maior** tabela antiga, pelos manifestos anunciados): com todos presentes ela começa na hora; faltando algum, espera o prazo `G` (`cluster.restore.grace`, 5 min)  
**Então:** passado `G` ela segue com um aviso e os nós presentes; com `cluster.restore.strict=true` ela fica retida até a operação de forçar, e forçar a libera mesmo antes de `G`.  
**Nível:** U  
**Testes:**
  - `src/cluster/restore/tests.rs::the_expected_nodes_are_the_members_of_the_biggest_old_table`
  - `src/cluster/restore/tests.rs::the_restoration_waits_for_the_expected_nodes_until_the_grace_period`
  - `src/cluster/restore/tests.rs::in_strict_mode_the_restoration_stays_held_after_the_grace_period_until_forced`

---

### UC-RTN-021

**Caso:** **Propriedade** (modelo de um cluster que para inteiro): com **todos os nós esperados presentes** e a regra da janela, nenhuma mensagem já confirmada (ack) é entregue de novo, sejam quais forem as paradas dos nós e os cortes dos logs  
**Então:** o teste varre 2000 histórias aleatórias e falha na primeira reentrega; o mesmo modelo **sem** a regra da janela produz reentregas (o teste prova que a propriedade tem dentes).  
**Nível:** U (modelo; o teste de cluster simulado é o UC-RTN-053)  
**Testes:**
  - `src/cluster/restore/tests.rs::with_every_expected_node_present_no_consumed_message_comes_back`
  - `src/cluster/restore/tests.rs::the_property_has_teeth_without_the_rule_of_the_window_a_consumed_message_comes_back`

---

### UC-RTN-022

**Caso:** **Propriedade** (o mesmo modelo, com nós ausentes): uma mensagem já confirmada só volta se **nenhum nó presente** registrou o ack dela; e, enquanto falta um nó esperado e `G` não passou, a restauração não começa (nem no modo estrito)  
**Então:** a reentrega residual da seção 10.10 do 07-cluster.md só acontece quando quem registrou a exclusão está ausente, e só depois de `G` (ou de forçar).  
**Nível:** U (modelo; o teste de cluster simulado vem com a restauração)  
**Testes:**
  - `src/cluster/restore/tests.rs::with_a_node_missing_only_what_every_logger_of_it_missed_can_come_back`
  - `src/cluster/restore/tests.rs::nothing_starts_before_the_grace_period_while_an_expected_node_is_missing`

---

### UC-RTN-023

**Caso:** O disco da vida anterior vira **sempre** uma pasta com o **ID antigo** no nome (`${storage.dir}/_lives/<ID antigo>`, com os tópicos e o manifesto), tenha o nó achado o cluster ou não; várias vidas convivem (um segundo reinício não apaga a primeira)
**Então:** o primeiro nó de um cluster novo também põe o disco com manifesto de lado, em vez de apagá-lo; uma vida sem mensagens guarda o manifesto, porque conta para os nós esperados; o ID da vida tem de ser um nome de pasta.
**Nível:** C
**Testes:**
  - `src/storage/messages/tests.rs::a_disk_with_a_manifest_becomes_the_folder_of_its_life_and_the_lives_coexist`
  - `tests/recovery.rs::a_restarted_process_joins_without_waiting_and_recovers_its_old_disk_afterwards`
  - `tests/recovery.rs::the_first_node_does_not_wipe_a_disk_that_has_a_manifest_it_keeps_it_as_a_life`

---

### UC-RTN-024

**Caso:** A vida em execução mantém o **manifesto** na raiz do disco: o ID, os **membros ativos** da tabela com os IPs, a versão da tabela, o `last_seen` e a marca d'água
**Então:** é gravado quando o nó fica ativo e a cada mudança da tabela, o `last_seen` anda a cada 10 s e na parada limpa, e a escrita é atômica (arquivo temporário e troca). A marca d'água é o maior instante que o gerador de IDs usou ou foi mandado respeitar ([07-cluster.md](07-cluster.md), seção 10.9); vai vazia até o nó gerar um ID.
**Nível:** C
**Testes:**
  - `tests/recovery.rs::the_running_life_keeps_its_manifest_and_moves_last_seen_on_a_clean_stop`
  - `src/cluster/restore/tests.rs::the_manifest_is_written_atomically_and_read_back`
  - `src/cluster/restore/tests.rs::a_folder_without_a_readable_manifest_is_not_a_life`

---

### UC-RTN-025

**Caso:** A **quarentena não é apagada** pela recuperação de hoje: a pasta de cada vida fica até o fim da restauração (voto, [07-cluster.md](07-cluster.md), seção 10.8)
**Então:** a recuperação das perdas devolve o que a lista pede, e a pasta da vida continua com os tópicos e o manifesto, inclusive quando o prazo de `cluster.recovery.timeout` esgota. Só as linhas que um primário confirmou na restauração (UC-RTN-026) saem dela.
**Nível:** C
**Testes:**
  - `tests/recovery.rs::a_restarted_process_joins_without_waiting_and_recovers_its_old_disk_afterwards`
  - `tests/recovery.rs::the_recovery_of_a_restarted_process_ends_at_the_timeout_even_if_a_node_stays_mute`

---


## FWD: Repasse de chamadas de cliente

### UC-FWD-001

**Caso:** Um nó que ainda não está íntegro (sincronizando) **repassa** a chamada de cliente a outro nó em vez de devolver erro. Vale só para rotas de cliente; `/health/*`, `/metrics`, `/metrics/topics/*`, `/node/drain` e as de comunicação entre nós não são repassadas.  
**Nível:** C  
**Testes:**
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`

---

### UC-FWD-003

**Caso:** Destino no drain  
**Então:** o **nó mais livre** (menor carga pelo sinal de vida, mais as chamadas já repassadas e em andamento por aquele destino), com empate sorteado; só entram nós prontos e fora de drain; a escolha é feita **a cada chamada**. Depois que o canal fecha, vale o último indicador e a última tabela conhecida.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/replication/forward/tests.rs::the_freest_destination_is_the_one_with_the_lowest_load`
  - `src/cluster/replication/forward/tests.rs::a_tie_leaves_every_tied_destination_to_be_drawn_and_no_candidate_leaves_none`
  - `tests/drain_cluster.rs::a_draining_node_forwards_each_call_to_the_node_with_the_lowest_load_of_the_last_heartbeat`

---

### UC-FWD-004

**Caso:** Repasse **transparente**  
**Então:** método, caminho, query, corpo e cabeçalhos seguem como vieram, e a resposta volta como o destino a deu (inclusive `409`, `413`, `429`); vale para todas as rotas de cliente, também o `GET` com long polling e `autoCreate`.  
**Nível:** C  
**Testes:**
  - `src/cluster/protocol/tests.rs::a_forwarded_reply_comes_back_as_the_destination_gave_it`
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`

---

### UC-FWD-009

**Caso:** Rate limit  
**Então:** aplicado uma vez, no nó que recebeu, por IP do cliente (o nó não valida o token); o destino não conta de novo, e a porta do cluster não tem rate limit. O IP do cliente já resolvido segue em cabeçalho interno.  
**Nível:** C  
**Testes:**
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`

---

### UC-FWD-011

**Caso:** Publicação em fila FIFO  
**Então:** mesmo com o nó pronto, é repassada ao **primário do grupo** (o destino é o dono, não o nó mais livre), por `POST /cluster/topics/{topic}/fifo/publish`; o primário confere (`421` se não for o dono) e a repetição depois do corpo é segura.  
**Nível:** C  
**Testes:**
  - `tests/fifo_cluster.rs::a_publication_from_any_node_is_coordinated_by_the_primary_of_the_group`

---


## DRN: Parada e modo drain (inclui o drain como save)

### UC-DRN-001

**Caso:** Os estados são `active` → `draining` → `drained` (`drainState`).  
**Nível:** U  
**Testes:**
  - `src/cluster/drain/tests.rs::the_api_drain_moves_memory_to_disk_and_ends_drained`
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-DRN-002

**Caso:** `SIGTERM` ou `SIGINT` com `drain.on-stop` ligado (padrão)  
**Então:** o nó entra em drain sozinho e, terminado o drain, **encerra com código 0**. Um segundo sinal durante o drain encerra na hora, sem terminar.  
**Nível:** C  
**Testes:**
  - `src/cluster/drain/tests.rs::the_signal_drain_waits_for_the_save_and_marks_the_trigger`
  - `src/cluster/drain/tests.rs::the_signal_waits_for_a_drain_the_api_already_started`

---

### UC-DRN-003

**Caso:** Com `drain.on-stop=false` o sinal encerra o processo na hora, como uma queda.  
**Nível:** C  
**Testes:**
  - `tests/messages.rs::without_drain_on_stop_what_was_only_in_memory_is_lost`

---

### UC-DRN-004

**Caso:** `POST /node/drain`  
**Então:** `202` `DrainStatus` com `trigger: "api"`, **sem encerrar** o processo; o nó fica em `drained`, fora do cluster e da rotação. Já em drain (`draining` ou `drained`): `200` sem efeito.  
**Nível:** C  
**Testes:**
  - `src/cluster/drain/tests.rs::the_api_drain_moves_memory_to_disk_and_ends_drained`
  - `src/cluster/drain/tests.rs::starting_a_drain_twice_changes_nothing`
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-DRN-005

**Caso:** `GET /node/drain` devolve `DrainStatus` (`drainState`, `trigger` `signal` ou `api` ou `null`, `startedAt`, `pendingMessages`, que chega a 0 quando `drained`).  
**Nível:** C  
**Testes:**
  - `src/cluster/drain/tests.rs::the_api_drain_moves_memory_to_disk_and_ends_drained`
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-DRN-006

**Caso:** As rotas de drain valem só para o nó que recebe a chamada; um IP fora de `operations.allowed-ips`  
**Então:** `403` `ops.ip-not-allowed`.  
**Nível:** I  
**Testes:**
  - `tests/operations.rs::the_operations_routes_only_accept_the_allowed_ips`

---

### UC-DRN-007

**Caso:** Passo 1  
**Então:** `/health/ready` passa a `503` na hora e `/health/live` segue `200`. O nó continua recebendo chamadas de cliente mas **não atende nenhuma**: repassa todas ao nó mais livre até o processo encerrar. Os long pollings em andamento são respondidos vazios; os novos, repassados.  
**Nível:** C  
**Testes:**
  - `src/cluster/drain/tests.rs::a_long_poll_waiting_when_the_drain_starts_answers_empty`
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-DRN-008

**Caso:** Passo 2  
**Então:** avisa os outros nós pelo canal com o sinal de estado "em drain" (idempotente): os pares deixam de pedir `take` a ele e de escolhê-lo como origem de carga; um `take` que ainda chegue é respondido vazio.  
**Nível:** C  
**Testes:**
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`
  - `tests/drain_cluster.rs::a_draining_node_answers_take_empty_and_the_peers_stop_asking`

---

### UC-DRN-009

**Caso:** Passo 3  
**Então:** o limite de memória efetivo cai a **zero**: toda mensagem nova, publicada ou recebida como réplica, vai direto para disco (arquivo e depois a linha). Os pares **continuam** mandando registros e commits ao nó até a saída.  
**Nível:** C  
**Testes:**
  - `tests/drain_cluster.rs::while_it_drains_the_node_writes_every_new_replica_straight_to_disk`

---

### UC-DRN-010

**Caso:** Passo 4  
**Então:** uma thread move para o disco as mensagens em memória **com os metadados** (`deliveryCount`, `invisibleUntil`, `receiptToken`), pelas threads de escrita de cada tópico, em paralelo entre tópicos, na ordem do overflow (primeiro os tópicos de menor taxa de leitura). As listas de prontos e de invisíveis são derivadas e refeitas depois.  
**Nível:** C  
**Testes:**
  - `src/cluster/drain/tests.rs::the_api_drain_moves_memory_to_disk_and_ends_drained`
  - `src/engine/messages/tests.rs::drain_saves_everything_in_memory_to_disk`
  - `tests/drain_cluster.rs::while_it_drains_the_node_writes_every_new_replica_straight_to_disk`
  - `tests/messages.rs::stopping_saves_memory_to_disk_and_the_next_start_resumes_it`

---

### UC-DRN-011

**Caso:** Passo 5  
**Então:** com a memória vazia, o nó coordena o **desregistro de si mesmo** pelo protocolo de duas fases (`POST /cluster/nodes/unregister` com `reason: drain` e `commit`), com a mesma regra de falha, **sem votação nem quórum de votação**. O commit tira o nó da tabela, recalcula o anel e rebalanceia os blocos; os novos primários assumem as filas voláteis dele.  
**Nível:** C  
**Testes:**
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`

---

### UC-DRN-012

**Caso:** Passo 6  
**Então:** fecha o canal com os pares (já com o nó fora da tabela: ninguém reconecta nem abre votação) e o estado vira `drained`. Por sinal, o processo espera as chamadas repassadas em andamento (dentro de `drain.timeout`) e encerra; pela API, segue repassando as chamadas que receber.  
**Nível:** C  
**Testes:**
  - `src/cluster/drain/tests.rs::the_signal_drain_waits_for_the_save_and_marks_the_trigger`
  - `tests/drain_cluster.rs::a_draining_node_forwards_client_calls_and_leaves_the_cluster_without_a_vote`

---

### UC-DRN-013

**Caso:** O desregistro voluntário segue a regra de uma mudança por vez  
**Então:** se há outra entrada, saída ou votação em curso, o pedido espera a vez, dentro de `drain.timeout`. Não há freezing.  
**Nível:** C  
**Testes:**
  - `tests/drain_cluster.rs::two_nodes_draining_at_once_leave_one_after_the_other`

---

### UC-DRN-014

**Caso:** Prazo estourado ou falha  
**Então:** o `drain.timeout` cobre o drain inteiro (passos 1 a 6); estourado, o nó registra o que sobrou em memória e a etapa em que parou (`error`) e encerra mesmo assim (se foi por sinal); pedido pela API, volta sozinho a `active` (D75), caindo na detecção e votação de sempre. Erro de I/O ou disco cheio no passo 4 não interrompe: o nó segue, conta o erro e o inclui no resultado.  
**Nível:** C  
**Testes:**
  - `src/cluster/drain/tests.rs::an_expired_timeout_leaves_the_node_draining`
  - `src/cluster/drain/tests.rs::an_api_drain_that_runs_out_of_time_goes_back_to_active`

---

### UC-DRN-016

**Caso:** Antes da saída (`draining` até o início do passo 5)  
**Então:** cancela o drain, o nó volta a `active`, a gravar em memória, continua membro; `200` `DrainStatus`.  
**Nível:** C  
**Testes:**
  - `src/cluster/drain/tests.rs::canceling_while_draining_stops_the_move`
  - `tests/drain_cluster.rs::canceling_before_the_node_left_keeps_it_in_the_cluster`
  - `tests/operations.rs::deleting_the_drain_brings_the_node_back_with_its_messages`

---

### UC-DRN-017

**Caso:** Durante o desregistro (passo 5 em andamento)  
**Então:** `409` `drain.conflict`; tente de novo quando estiver `drained`. Com o processo já parando por sinal: `409` `drain.conflict`.  
**Nível:** C  
**Testes:**
  - `src/cluster/drain/tests.rs::with_the_process_stopping_by_signal_cancel_is_a_conflict`
  - `tests/drain_cluster.rs::canceling_a_drain_that_is_leaving_is_a_conflict`

---

### UC-DRN-018

**Caso:** Depois da saída (`drained`)  
**Então:** o nó entra como **nó novo**, com **ID novo**, bootstrap completo e nova posição no anel; responde `202`, `drainState` volta a `active`, e o estado do nó passa por `joining` e `syncing`. Antes de limpar o estado local faz a recuperação de mensagens perdidas (UC-RTN-001 a UC-RTN-006). Sem freezing.  
**Nível:** C  
**Testes:**
  - `src/cluster/drain/tests.rs::leaving_the_drained_state_returns_as_a_new_node`
  - `tests/drain_cluster.rs::after_leaving_the_node_returns_as_a_new_node_with_a_new_id`
  - `tests/recovery.rs::a_node_that_left_by_drain_recovers_the_lost_messages_before_it_returns_as_a_new_node`

---

### UC-DRN-019

**Caso:** `DELETE /node/drain` em `active`  
**Então:** `200`, nada a cancelar.  
**Nível:** C  
**Testes:**
  - `src/cluster/drain/tests.rs::canceling_without_a_drain_has_nothing_to_cancel`
  - `tests/operations.rs::deleting_the_drain_brings_the_node_back_with_its_messages`

---

### UC-DRN-020

**Caso:** Métricas e logs do drain  
**Então:** `taba.node.drain.state`, `taba.node.drain.pending`; log `info` (iniciado por sinal ou API, concluído, cancelado, volta como novo) e `error` (estouro de `drain.timeout` com o que sobrou, erro de I/O).  
**Nível:** C  
**Testes:**
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-DRN-029

**Caso:** Um consumidor confirma ou estende uma mensagem que recebeu de um nó que entrou em drain, sem outro nó para repassar  
**Então:** `503 cluster.node-draining` com `Retry-After`: o nó que saiu já não está na própria tabela e o recibo não sobrevive ao fim do drain; quando o nó volta, a mensagem é entregue de novo com um `receiptToken` novo (PRB-005)  
**Nível:** I  
**Testes:**
  - `tests/operations.rs::a_drained_node_refuses_the_ack_and_the_message_comes_back_when_it_returns`

---


## DEV: Perfil de um nó (o antigo modo desenvolvimento)

### UC-DEV-002

**Caso:** Com `replication.factor=1` e sem `cluster.entry-address` o nó sobe sozinho, sem bootstrap; a porta do cluster é aberta e só serve `/cluster/*`, e a de cliente responde `404` a essas rotas.  
**Nível:** I  
**Testes:**
  - `tests/listeners.rs::a_node_with_factor_one_starts_alone_and_keeps_the_cluster_routes_off_the_client_port`

---

### UC-DEV-011

**Caso:** `GET /health/cluster` devolve o mesmo com `scope=cluster` e `scope=node`, em formato de cluster de um nó só; o Prometheus lê o nó, com uma série só.  
**Nível:** I  
**Testes:**
  - `tests/metrics.rs::metrics_is_the_prometheus_text_of_this_node_only`

---

### UC-DEV-012

**Caso:** A definição de tópicos é gravada no `_node.db` do próprio nó, sem bootstrap nem carga de tópicos de outro nó, e volta depois de um reinício (a restauração do disco).  
**Nível:** I  
**Testes:**
  - `tests/topics.rs::definitions_are_saved_in_the_node_database_and_resumed_after_a_restart`

---


## SEG: Portas, TLS mútuo e certificados do cluster

### UC-SEG-001

**Caso:** O nó atende em três listeners separados  
**Então:** cliente (`api.port`), cluster (`cluster.port`) e operação (`operations.port`, opcional). As três portas precisam ser diferentes; valores repetidos ou uma porta ocupada impedem o nó de subir.  
**Nível:** I  
**Testes:**
  - `tests/listeners.rs::client_port_hides_cluster_routes_and_cluster_port_serves_only_cluster_routes`
  - `tests/startup.rs::an_occupied_api_port_stops_startup_naming_the_port`
  - `tests/startup.rs::an_occupied_cluster_port_stops_startup_in_production`

---

### UC-SEG-002

**Caso:** A porta de cliente responde `404` a `/cluster/*`; a porta do cluster responde `404` a tudo que não seja `/cluster/*`.  
**Nível:** I, C  
**Testes:**
  - `tests/cluster_api.rs::the_cluster_port_serves_only_cluster_routes_and_the_client_port_none`
  - `tests/listeners.rs::client_port_hides_cluster_routes_and_cluster_port_serves_only_cluster_routes`

---

### UC-SEG-003

**Caso:** As rotas de operação ficam só na `operations.port` (sempre aberta, padrão 9090); na `api.port` existem apenas `/health/live` e `/health/ready` (sem token) e `/metrics` (qualquer token válido), e o resto responde `404`.  
**Nível:** I  
**Testes:**
  - `tests/listeners.rs::the_operations_routes_live_on_their_own_port_and_the_client_port_only_has_the_probes`

---

### UC-SEG-004

**Caso:** A porta do cluster não tem rate limit nem leitura de IP do cliente  
**Então:** os cabeçalhos de `client-ip.headers` são ignorados nela.  
**Nível:** C  
**Testes:**
  - `tests/mtls.rs::only_members_use_the_cluster_routes_and_the_caller_is_the_connection_ip_not_a_header`

---

### UC-SEG-006

**Caso:** As rotas de operação não têm autenticação; a proteção é de rede (porta própria e `operations.allowed-ips`).  
**Nível:** I  
**Testes:**
  - `tests/mtls.rs::the_operations_routes_have_no_authentication`

---

### UC-SEG-007

**Caso:** Com a pasta de certificados (`cluster.tls.dir`, padrão `<secrets.dir>/tls`) existente, o TLS mútuo liga **sozinho** e a porta do cluster passa a exigir TLS; sem a pasta (padrão não existe e `cluster.tls.dir` não definido), atende em HTTP puro com aviso (`warn`) no log.  
**Nível:** C  
**Testes:**
  - `tests/mtls.rs::three_real_nodes_form_a_cluster_over_mutual_tls_and_replicate`
  - `tests/mtls.rs::without_the_certificates_folder_the_cluster_port_is_plain_http`
  - `src/config/tests.rs::the_calls_go_out_from_the_advertised_ip_unless_turned_off`
  - `tests/secrets.rs::a_node_mounting_the_folder_from_init_turns_authentication_on_by_itself`

---

### UC-SEG-008

**Caso:** Pasta existente sem ao menos um par válido (`.crt` + `.key`)  
**Então:** o nó **não sobe**. `cluster.tls.dir` definido que não existe: o nó não sobe.  
**Nível:** I  
**Testes:**
  - `src/cluster/tls/tests.rs::a_folder_without_a_valid_pair_does_not_open`
  - `tests/mtls.rs::a_folder_whose_pair_is_not_valid_stops_the_node_from_starting`
  - `tests/mtls.rs::a_certificates_folder_that_does_not_exist_is_a_start_error`

---

### UC-SEG-009

**Caso:** O nó **aceita** quem apresentar um certificado igual a um da pasta, ou emitido por um deles, desde que ainda não tenha expirado (`notAfter`); a data de início não conta para a confiança.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/tls/tests.rs::it_trusts_an_equal_certificate_and_ignores_the_start_date`
  - `src/cluster/tls/tests.rs::an_expired_certificate_is_neither_trusted_nor_presented`
  - `tests/mtls.rs::the_handshake_refuses_who_does_not_present_a_certificate_the_node_accepts`
  - `tests/mtls.rs::an_expired_certificate_is_not_accepted_and_is_not_presented`

---

### UC-SEG-010

**Caso:** O nó **apresenta** o par de início mais recente que já começou a valer (`notBefore` ≤ agora) e ainda não expirou, ao receber e ao abrir uma conexão (HTTP e WebSocket `/cluster/channel`).  
**Nível:** U, C  
**Testes:**
  - `src/cluster/tls/tests.rs::it_presents_the_newest_pair_that_has_already_started`
  - `tests/mtls.rs::rotation_needs_no_restart_the_new_pair_is_trusted_first_and_presented_when_it_starts`

---

### UC-SEG-011

**Caso:** Cada lado exige que o outro apresente um certificado aceito; sem isso o handshake falha **antes** de qualquer resposta HTTP e nenhuma rota é alcançada. O nome do host não é verificado (os nós se conectam por IP).  
**Nível:** C  
**Testes:**
  - `tests/mtls.rs::three_real_nodes_form_a_cluster_over_mutual_tls_and_replicate`
  - `tests/mtls.rs::the_handshake_refuses_who_does_not_present_a_certificate_the_node_accepts`

---

### UC-SEG-012

**Caso:** Um `.crt` sem `.key` serve só para confiar; um par é `<nome>.crt` mais `<nome>.key` de mesmo nome. A pasta pode ter vários pares ao mesmo tempo.  
**Nível:** U  
**Testes:**
  - `src/cluster/tls/tests.rs::a_crt_without_key_only_serves_to_trust_and_a_key_without_crt_is_incomplete`

---

### UC-SEG-013

**Caso:** A pasta é recarregada sozinha a cada `cluster.tls.reload-interval` (padrão 60 s), sem reiniciar. Recarga com arquivo ilegível, par incompleto ou certificado inválido  
**Então:** o nó **mantém o conjunto anterior** e registra `error`; o conjunto só muda quando a pasta inteira é válida.  
**Nível:** C  
**Testes:**
  - `src/cluster/tls/tests.rs::a_reload_with_an_invalid_folder_keeps_the_previous_set_and_a_valid_one_replaces_it`
  - `tests/mtls.rs::rotation_needs_no_restart_the_new_pair_is_trusted_first_and_presented_when_it_starts`

---

### UC-SEG-014

**Caso:** Rotação sem reiniciar  
**Então:** (1) gerar o certificado com início no futuro (`--starts-in`), (2) acrescentá-lo à pasta: cada nó o percebe em até `reload-interval` e passa a **confiar** nele, mas segue apresentando o antigo, (3) quando a data de início chega, todos passam a apresentar o novo sozinhos, (4) o antigo deixa de ser aceito quando expira.  
**Nível:** C  
**Testes:**
  - `tests/mtls.rs::rotation_needs_no_restart_the_new_pair_is_trusted_first_and_presented_when_it_starts`

---

### UC-SEG-015

**Caso:** Conexões já abertas (como o canal WebSocket) seguem com o certificado antigo até caírem, o que é inofensivo porque ele continua aceito até expirar.  
**Nível:** C  
**Testes:**
  - `tests/mtls.rs::rotation_needs_no_restart_the_new_pair_is_trusted_first_and_presented_when_it_starts`

---

### UC-SEG-016

**Caso:** Um certificado expirado deixa de ser aceito e de ser apresentado. A partir de `cluster.tls.expiry-warning` (30 dias) antes do `notAfter` do certificado em uso, o nó registra `warn` e expõe `taba.cluster.tls.expires_in`.  
**Nível:** C  
**Testes:**
  - `src/cluster/tls/tests.rs::an_expired_certificate_is_neither_trusted_nor_presented`
  - `tests/mtls.rs::an_expired_certificate_is_not_accepted_and_is_not_presented`

---

### UC-SEG-017

**Caso:** Uma CA na pasta (`.crt` de CA para confiar mais o par do próprio nó para apresentar)  
**Então:** os certificados emitidos por ela são aceitos.  
**Nível:** C  
**Testes:**
  - `src/cluster/tls/tests.rs::a_ca_in_the_folder_makes_the_certificates_it_issued_accepted`
  - `tests/mtls.rs::a_ca_in_the_folder_makes_the_certificates_it_issued_accepted`

---

### UC-SEG-018

**Caso:** Um chamador que não consta na tabela de membros recebe `403` `cluster.not-member` em qualquer rota `/cluster/*`, **exceto** as que aceitam quem ainda não é membro (`GET /cluster/nodes`, `POST /cluster/nodes/join`, `GET /cluster/message-loss`, `POST /cluster/messages/recover`); o repasse aceita também os nós que saíram por drain.  
**Nível:** C  
**Testes:**
  - `tests/cluster.rs::only_members_call_the_phase_routes_but_anyone_lists_and_asks_to_join`
  - `tests/cluster_api.rs::a_caller_that_is_not_a_member_is_refused_on_the_phase_routes`
  - `tests/mtls.rs::only_members_use_the_cluster_routes_and_the_caller_is_the_connection_ip_not_a_header`

---

### UC-SEG-019

**Caso:** `taba init --out <pasta>` cria de uma vez o primeiro certificado em `tls/` e o token raiz em `root-token` (mínimo 32 caracteres).  
**Nível:** I  
**Testes:**
  - `src/cli/tests.rs::init_needs_the_out_folder_and_defaults_to_five_years`
  - `src/secrets/tests.rs::init_creates_the_certificate_in_tls_and_a_root_token_of_at_least_32_characters`
  - `tests/secrets.rs::init_creates_the_certificate_and_the_root_token_and_refuses_to_run_twice`

---

### UC-SEG-020

**Caso:** `taba cert generate --days <n> [--starts-in <duração>] --out <pasta>` cria um par `cluster-<data de início>.crt` e `.key` (gerações sucessivas não se sobrescrevem), autoassinado e válido para servidor e cliente; `--starts-in` define o `notBefore` no futuro (padrão  
**Então:** agora, com folga de alguns minutos).  
**Nível:** I  
**Testes:**
  - `src/cli/tests.rs::cert_generate_takes_days_out_and_an_optional_start_delay`
  - `src/secrets/tests.rs::a_certificate_is_self_signed_and_valid_for_server_and_client`
  - `src/secrets/tests.rs::the_name_carries_the_start_date_and_the_key_is_a_pem_private_key`
  - `src/secrets/tests.rs::without_starts_in_it_starts_a_few_minutes_ago`
  - `src/secrets/tests.rs::nothing_is_overwritten_and_no_half_pair_is_left`
  - `src/secrets/tests.rs::init_never_overwrites_an_existing_root_token`
  - `tests/secrets.rs::cert_generate_adds_a_pair_named_after_its_start_date`

---

### UC-SEG-021

**Caso:** `taba token generate` imprime um segredo aleatório de 256 bits avulso.  
**Nível:** I  
**Testes:**
  - `src/cli/tests.rs::token_generate_takes_nothing_else`
  - `tests/secrets.rs::token_generate_prints_a_fresh_secret_each_time`

---

### UC-SEG-022

**Caso:** O IP anunciado do nó (`cluster.advertise-addresses` ou o descoberto) é um IP desta máquina, com `cluster.outgoing.bind-advertised` no padrão (`true`)  
**Então:** as chamadas aos pares saem desse IP, então o par o reconhece como membro mesmo numa máquina com várias interfaces ou em loopback, em vez de responder `403 cluster.not-member` (PRB-051); um IP anunciado que não é local (atrás de NAT), ou a chave em `false`, deixa a escolha ao sistema  
**Nível:** C  
**Testes:**
  - `tests/mtls.rs::three_real_nodes_form_a_cluster_over_mutual_tls_and_replicate`
  - `tests/mtls.rs::without_the_certificates_folder_the_cluster_port_is_plain_http`

---


## OPS: Observabilidade (OpenTelemetry), estatísticas, métricas e saúde

### UC-OPS-001

**Caso:** `GET /health/live`  
**Então:** `200` `HealthResponse` com `health: "live"` enquanto o processo responde.  
**Nível:** I  
**Testes:**
  - `tests/listeners.rs::a_single_node_is_live_and_ready`

---

### UC-OPS-002

**Caso:** `GET /health/ready`  
**Então:** `200` com `health: "ready"` quando o nó está registrado (commit confirmado) e com **toda a sincronização concluída**; `503` com `health: "not-ready"` e `reason` (`bootstrapping`, `syncing`, `returning`, `draining`, `drained` ou `failed`) caso contrário.  
**Nível:** C  
**Testes:**
  - `src/cluster/state/tests.rs::a_failed_node_is_not_ready`
  - `tests/listeners.rs::a_single_node_is_live_and_ready`
  - `tests/listeners.rs::production_node_without_cluster_protocol_is_live_but_not_ready`
  - `tests/operations.rs::a_corrupt_topic_database_fails_the_node`

---

### UC-OPS-003

**Caso:** `/health/live` e `/health/ready` **não** devolvem `ErrorResponse`  
**Então:** o corpo é sempre `HealthResponse`. Essas duas rotas não consultam outros nós.  
**Nível:** I  
**Testes:**
  - `tests/listeners.rs::production_node_without_cluster_protocol_is_live_but_not_ready`

---

### UC-OPS-004

**Caso:** Em drain (`draining` ou `drained`) `/health/ready` responde `503` e `/health/live` segue `200`.  
**Nível:** C  
**Testes:**
  - `tests/operations.rs::the_api_drain_takes_the_node_out_of_rotation_and_saves_the_memory`

---

### UC-OPS-005

**Caso:** `/health/live`, `/health/ready`, `/metrics` e `/health/cluster?scope=node` nunca respondem `429`.  
**Nível:** I  
**Testes:**
  - `tests/topic_stats.rs::the_json_routes_count_in_the_ops_category_and_metrics_does_not`

---

### UC-OPS-006

**Caso:** `GET /metrics` devolve texto do Prometheus (`text/plain; version=0.0.4`; OpenMetrics com `Accept: application/openmetrics-text`) **só com as métricas deste nó** e não aceita parâmetros; o nó não consulta outros nós para responder.  
**Nível:** I  
**Testes:**
  - `src/telemetry/prometheus/tests.rs::open_metrics_drops_total_from_the_family_and_ends_with_eof`
  - `tests/metrics.rs::metrics_is_the_prometheus_text_of_this_node_only`

---

### UC-OPS-007

**Caso:** `/metrics` com `telemetry.prometheus.enabled` desligado  
**Então:** `404` `route.not-found`; IP fora de `operations.allowed-ips`: `403` `ops.ip-not-allowed`.  
**Nível:** I  
**Testes:**
  - `tests/metrics.rs::metrics_is_404_when_off_and_403_for_an_ip_outside_the_list`

---

### UC-OPS-011

**Caso:** Mapeamento de nomes OTel → Prometheus  
**Então:** pontos viram `_`, a unidade vira sufixo (`_seconds`, `_bytes`; `_ratio` só na unidade `1`, para razões de verdade), unidades anotadas entre chaves (`{message}`, `{flag}`) não geram sufixo, contadores ganham `_total`, histogramas viram `_bucket`/`_sum`/`_count`, atributos viram rótulos; `service.namespace/service.name` vira `job`, `service.instance.id` vira `instance`, e `target_info` leva os demais atributos de recurso.  
**Nível:** U  
**Testes:**
  - `src/telemetry/prometheus/tests.rs::names_map_from_opentelemetry_to_prometheus`
  - `src/telemetry/prometheus/tests.rs::counters_get_total_and_the_unit_is_not_repeated`
  - `src/telemetry/prometheus/tests.rs::histograms_become_bucket_sum_and_count_with_attributes_as_labels`
  - `src/telemetry/prometheus/tests.rs::the_resource_becomes_target_info`

---

### UC-OPS-012

**Caso:** Métricas de nó  
**Então:** cardinalidade limitada; **nunca** carregam tags nem o nome do tópico; `http.route` é sempre o **template** (`/topics/{topic}/messages`), nunca o caminho real; o ID da mensagem nunca é rótulo.  
**Nível:** U, I  
**Testes:**
  - `src/telemetry/metrics/tests.rs::counters_add_up_per_series`
  - `tests/metrics.rs::requests_are_measured_by_route_template_never_by_topic_or_path`

---

### UC-OPS-013

**Caso:** OTLP e `/metrics` são alimentados pelos mesmos instrumentos  
**Então:** as métricas são as mesmas nas duas saídas; o OTLP envia por *push* as métricas do próprio nó, sem fan-out e sem lista de alvos.  
**Nível:** I  
**Testes:**
  - `src/telemetry/otlp/metrics/tests.rs::each_instrument_kind_becomes_the_matching_otlp_aggregation`
  - `src/telemetry/otlp/metrics/tests.rs::the_request_carries_the_resource_the_scope_and_skips_families_without_series`
  - `tests/otlp.rs::otlp_over_http_protobuf_sends_metrics_traces_and_logs_with_the_headers`

---

### UC-OPS-014

**Caso:** Métricas de tópico exportadas por `telemetry.topics.mode`  
**Então:** `off` (padrão: nenhuma), `by-tags` (agregado pelas tags de `telemetry.topics.group-by-tags`, no atributo `taba.topic.tag.<chave>`) e `per-topic` (uma série por tópico, em `messaging.destination.name`, até `telemetry.topics.max-topics`, o excedente agregado em `messaging.destination.name="_other"`). `taba.topic.oldest_timestamp` não tem série no nó sem mensagens do tópico.  
**Nível:** U, I  
**Testes:**
  - `tests/metrics.rs::topic_metrics_are_off_by_default`
  - `tests/metrics.rs::per_topic_mode_has_one_series_per_topic_and_no_oldest_without_messages`
  - `tests/metrics.rs::per_topic_mode_folds_the_topics_above_the_ceiling_into_other`
  - `tests/metrics.rs::by_tags_mode_sums_by_tag_value_and_never_names_a_topic`

---

### UC-OPS-016

**Caso:** Métricas de processo e host, com os nomes padrão  
**Então:** `process.uptime`, `process.cpu.utilization`, `process.memory.usage`, `process.thread.count` (threads do SO, sem as tasks do tokio), `process.open_file_descriptor.count`, e `taba.node.connections`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::publish_errors_are_counted_per_topic_and_not_for_missing_topics`
  - `src/telemetry/process/tests.rs::status_gives_the_resident_memory_and_the_threads`
  - `src/telemetry/process/tests.rs::stat_cpu_counts_from_the_last_parenthesis`
  - `src/telemetry/process/tests.rs::utilization_is_measured_between_two_readings`
  - `tests/metrics.rs::metrics_is_the_prometheus_text_of_this_node_only`
  - `tests/metrics.rs::on_linux_the_process_metrics_have_memory_threads_and_files`

---

### UC-OPS-017

**Caso:** `GET /health/cluster?scope=node`  
**Então:** leitura local, `200` `ClusterStatus` com um só item em `nodes`, cujo `status` é o `NodeStatus` (`nodeId`, `version`, `state`, `drainState`, `startedAt`, `collectedAt`, `storage`, `signals`), **sem** as métricas.  
**Nível:** I  
**Testes:**
  - `tests/operations.rs::cluster_health_describes_the_single_node`

---

### UC-OPS-018

**Caso:** `GET /health/cluster` (`scope=cluster`, o padrão)  
**Então:** consulta todos os nós (`GET /cluster/status`) e devolve `ClusterStatus` (`scope`, `collectedAt`, `partial`, `worstCondition`, `conditions`, `summary` com `members` por estado, `membersVersion`, `quorumAvailable`, `syncingBlocks`, e `nodes`). Um nó que não responde aparece com `reachable: false` e `status: null`, sem falhar a chamada; `scope` desconhecido: `400`.  
**Nível:** C  
**Testes:**
  - `tests/conditions.rs::every_node_answers_its_status_and_a_healthy_cluster_reports_ok`
  - `tests/conditions.rs::a_node_that_does_not_answer_is_unreachable_and_the_blocks_it_leads_are_at_risk`
  - `tests/metrics.rs::free_disk_space_is_a_metric_and_below_the_minimum_is_storage_pressure`
  - `tests/operations.rs::cluster_health_describes_the_single_node`

---

### UC-OPS-019

**Caso:** `GET /metrics/topics`  
**Então:** `Page<TopicStats>` paginada **sempre por nome**, com `scope` (`cluster` ou `node`), `tag.<chave>`, `condition`, `fields` (`name` e `id` vêm sempre) e `groupBy` (uma linha por valor da tag, `TopicStatsGroup`, com as quantidades somadas e as datas pelo menor valor).  
**Nível:** I, C  
**Testes:**
  - `tests/topic_stats.rs::lists_the_topics_by_name_with_their_numbers_and_the_dead_letter_too`
  - `tests/topic_stats.rs::pages_by_name_and_validates_the_parameters`
  - `tests/topic_stats.rs::group_by_a_tag_gives_one_row_per_value_with_the_sums`
  - `tests/topic_stats.rs::the_json_routes_count_in_the_ops_category_and_metrics_does_not`

---

### UC-OPS-021

**Caso:** `GET /metrics/topics/{topic}`  
**Então:** `TopicStatsDetail` (`TopicStats` mais `topGroups`, até `stats.topics.top-groups`); `404` `topic.not-found`; num distribuidor devolve só `distributor`.  
**Nível:** I  
**Testes:**
  - `tests/topic_stats.rs::the_detail_adds_the_largest_groups_and_404s_for_unknown_topics`

---

### UC-OPS-022

**Caso:** `GET /metrics/topics/{topic}/groups`  
**Então:** `Page<GroupStats>` por `groupId` (UC-GRP-015); `top` e `cursor` juntos: `400` `validation.failed`.  
**Nível:** I  
**Testes:**
  - `tests/topic_stats.rs::the_groups_route_lists_pages_filters_and_tops_the_groups`

---

### UC-OPS-023

**Caso:** Visão do nó × visão do cluster no `/stats/topics` (`scope=node` ou o padrão, do cluster)  
**Então:** **só o primário conta** (senão a soma seria multiplicada pelo fator de replicação); o cluster soma `visibleMessages`, `invisibleMessages` e `depth`, e `oldestMessageAt` é a **menor** data entre os nós; `oldestAge = agora − oldestMessageAt`.  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/blocks.rs::only_the_owner_counts_a_message_in_the_visible_invisible_and_oldest_numbers`
  - `src/http/topic_stats/raw/tests.rs::the_cluster_view_adds_what_each_primary_counts_and_takes_the_oldest_date`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C.

---

### UC-OPS-024

**Caso:** Um nó sem mensagens do tópico tem `oldestMessageAt` **ausente**, nunca zero (um zero venceria o "mais antigo").  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::the_counters_follow_each_transition_of_a_message`
  - `tests/topic_stats.rs::lists_the_topics_by_name_with_their_numbers_and_the_dead_letter_too`

---

### UC-OPS-026

**Caso:** Cada nó mantém contadores locais por tópico, atualizados nas **transições** (publicação +1 visível; entrega −1 visível +1 invisível; vencimento −1 invisível +1 visível; ack −1 no estado em que estava), sem varrer mensagens a cada consulta.  
**Nível:** U  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::the_counters_follow_each_transition_of_a_message`

---

### UC-OPS-028

**Caso:** Condições do tópico  
**Então:** `idle` (sem publicação nem consumo há `stats.topics.idle-after`), `backlog` (`depth` ou `oldestAge` acima do limite), `stalled` (há mensagens mas nenhum consumo há `stats.topics.stalled-after`), `noisy-group`, `group-stalled` (só FIFO), `memory-pressure` (a maior parte em disco); `worstCondition` é a de maior severidade.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/stats/tests.rs::a_limit_that_was_not_set_turns_its_condition_off`
  - `src/engine/messages/stats/tests.rs::backlog_fires_on_depth_or_on_age`
  - `src/engine/messages/stats/tests.rs::stalled_needs_messages_and_no_consumption_for_the_whole_period`
  - `src/engine/messages/stats/tests.rs::idle_counts_from_the_last_publish_or_consume_or_the_baseline`
  - `src/engine/messages/stats/tests.rs::noisy_group_needs_two_groups_and_more_than_the_share`
  - `src/engine/messages/stats/tests.rs::memory_pressure_is_most_of_the_topic_on_disk`
  - `src/engine/messages/stats/tests.rs::group_stalled_follows_what_the_index_found`
  - `src/engine/messages/stats/tests.rs::warnings_come_before_infos`
  - `tests/topic_stats.rs::noisy_group_fires_with_two_groups_and_the_largest_over_the_share`
  - `tests/topic_stats.rs::backlog_stalled_and_idle_follow_the_configured_limits_and_the_clock`
  - `tests/topic_stats.rs::memory_pressure_means_most_of_the_topic_is_on_disk`
  - `tests/topic_stats.rs::group_stalled_fires_when_a_fifo_head_is_delivered_too_often_without_ack`
  - `tests/topic_stats.rs::with_the_defaults_a_fifo_group_stuck_on_its_head_is_reported`

---

### UC-OPS-029

**Caso:** A dead-letter aparece em `/metrics/topics` e em `/topics`, com `deadLetter: true`, `source` e as `tags` da fila de origem.  
**Nível:** I  
**Testes:**
  - `tests/topic_stats.rs::lists_the_topics_by_name_with_their_numbers_and_the_dead_letter_too`

---

### UC-OPS-031

**Caso:** Traces  
**Então:** um por operação de cliente (publicação, consumo, ack), por bloco sincronizado (um span por lote, com o nó de origem), por registro e desregistro de nó e votação (um span por nó consultado); atributos: tags do tópico, ID da mensagem, bloco, nós, número da tentativa. O ID da mensagem vai em trace e log, nunca em métrica.  
**Nível:** C  
**Testes:**
  - `tests/otlp.rs::a_cluster_write_is_one_trace_with_a_register_and_a_commit_span_per_node`
  - `tests/otlp.rs::a_synced_block_is_one_trace_with_a_span_per_batch_naming_the_source_node`
  - `tests/otlp.rs::an_exclusion_vote_is_one_trace_with_a_span_per_voter`
  - `tests/otlp.rs::the_trace_context_travels_to_the_other_nodes_of_a_real_cluster`

---

### UC-OPS-032

**Caso:** Logs estruturados (JSON ou OTLP) com `trace_id` e `span_id` e as tags do tópico; o nível é `telemetry.logs.level`, com a severidade do OpenTelemetry; logs por mensagem no caminho quente ficam em `debug`; `telemetry.logs.events` acrescenta os eventos de diagnóstico (`taba::event`) qualquer que seja o nível.  
**Nível:** I  
**Testes:**
  - `src/config/tests.rs::the_log_format_defaults_to_text_and_comes_from_yaml_or_env`
  - `src/config/tests.rs::the_diagnostic_events_are_off_by_default_and_turned_on_by_their_own_key`
  - `tests/otlp.rs::logs_carry_trace_id_span_id_severity_and_the_event_name`
  - `tests/otlp.rs::the_otlp_log_level_follows_telemetry_logs_level`
  - `tests/otlp.rs::telemetry_logs_events_exports_the_diagnostic_events_above_the_level_of_the_logs`

---

### UC-OPS-033

**Caso:** Eventos pontuais (não condições de saúde), como *log records* com `event.name`  
**Então:** `taba.distributor.no_target`, `taba.distributor.partial`, `taba.volatile.deleted`, `taba.volatile.check_blocked`, `taba.message.dead_lettered`, `taba.message.deduplicated`, `taba.message.expired` e `taba.message.lost`; o tópico vai em `messaging.destination.name`.  
**Nível:** I, C  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::a_dead_lettered_message_raises_the_event_and_the_counters`
  - `src/engine/messages/tests/stats_events.rs::an_expired_message_raises_the_event_and_the_counters`
  - `src/engine/messages/tests/stats_events.rs::a_deduplicated_publication_raises_the_event_and_the_counters`
  - `src/engine/messages/tests/stats_events.rs::a_distributor_raises_no_target_and_partial_and_counts_its_copies`

---

### UC-OPS-034

**Caso:** Overflow para disco  
**Então:** log `info` com **resumo periódico**, não por mensagem; erro de I/O: `error`.  
**Nível:** I  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::the_overflow_goes_to_the_log_as_one_periodic_summary_and_not_per_message`

---

### UC-OPS-035

**Caso:** Acesso às rotas de operação  
**Então:** a porta de operação responde a quem a alcançar; com `operations.allowed-ips`, só os IPs/CIDR da lista acessam (os demais: `403`), enquanto a `api.port` e suas sondas continuam abertas.  
**Nível:** I  
**Testes:**
  - `tests/operations.rs::the_operations_routes_only_accept_the_allowed_ips`

---

### UC-OPS-036

**Caso:** O nó não sobe se `operations.port` estiver ocupada ou se `operations.allowed-ips` tiver entrada inválida.  
**Nível:** I  
**Testes:**
  - `src/config/tests.rs::allowed_ips_must_be_valid_addresses_or_cidr`
  - `tests/startup.rs::an_occupied_operations_port_stops_startup`

---

### UC-OPS-038

**Caso:** Perda de mensagem não gera métrica nem condição (só log e a tabela `losses`)  
**Então:** ver UC-SIN-027 e UC-SIN-028.  
**Nível:** C  
**Testes:**
  - `tests/sync.rs::a_message_that_is_listed_but_has_no_content_anywhere_is_a_loss_and_the_sync_goes_on`

---

### UC-OPS-039

**Caso:** A exportação OTLP é configurada pelas variáveis padrão do SDK, sem prefixo `TABA_`  
**Então:** sem `OTEL_EXPORTER_OTLP_ENDPOINT` o OTLP fica desligado; com ele, o nó envia métricas, traces e logs; `OTEL_EXPORTER_OTLP_PROTOCOL` escolhe `grpc` (padrão) ou `http/protobuf`; `OTEL_EXPORTER_OTLP_HEADERS` e o certificado valem.  
**Nível:** I  
**Testes:**
  - `src/config/tests.rs::without_otel_exporter_otlp_endpoint_the_otlp_is_off`
  - `src/config/tests.rs::the_otlp_protocol_defaults_to_grpc_and_accepts_http_protobuf`
  - `src/config/tests.rs::an_invalid_otlp_setting_stops_the_start_with_every_problem_listed`
  - `tests/otlp.rs::otlp_over_http_protobuf_sends_metrics_traces_and_logs_with_the_headers`
  - `tests/otlp.rs::otlp_defaults_to_grpc_and_sends_the_three_signals`
  - `tests/otlp.rs::otlp_over_grpc_trusts_the_certificate_in_otel_exporter_otlp_certificate`

---

### UC-OPS-040

**Caso:** Atributos de recurso em toda a telemetria  
**Então:** `service.name=taba`, `service.namespace` e `deployment.environment.name` vindos de `OTEL_RESOURCE_ATTRIBUTES`, `service.instance.id` igual ao ID do nó (novo a cada início) e `service.version`.  
**Nível:** U, I  
**Testes:**
  - `src/config/tests.rs::the_otel_variables_give_the_resource_attributes_and_the_service_name_wins`
  - `src/telemetry/otlp/metrics/tests.rs::the_request_carries_the_resource_the_scope_and_skips_families_without_series`
  - `src/telemetry/prometheus/tests.rs::the_resource_becomes_target_info`
  - `tests/metrics.rs::the_resource_attributes_come_from_the_otel_variables_and_the_node`
  - `tests/otlp.rs::otlp_over_http_protobuf_sends_metrics_traces_and_logs_with_the_headers`

---

### UC-OPS-041

**Caso:** Nomes conforme o OpenTelemetry  
**Então:** nenhuma métrica ou atributo `msg.*`; HTTP em `http.server.request.duration`, `http.server.active_requests` e os tamanhos de corpo (sem contador de requisições à parte), com `http.request.method`, `http.route`, `http.response.status_code`, `error.type`, `url.scheme` e `server.port` (que distingue as três portas); chamadas entre nós em `http.client.request.duration`; unidade sem sufixo no nome, e `1` só em razões.  
**Nível:** U, I  
**Testes:**
  - `src/telemetry/metrics/tests.rs::counters_add_up_per_series`
  - `src/telemetry/metrics/tests.rs::names_follow_the_opentelemetry_vocabulary`
  - `src/telemetry/prometheus/tests.rs::histograms_become_bucket_sum_and_count_with_attributes_as_labels`
  - `tests/metrics.rs::requests_are_measured_by_route_template_never_by_topic_or_path`

---

### UC-OPS-043

**Caso:** Os spans de mensageria levam `messaging.system=taba`, `messaging.destination.name`, `messaging.operation.type` e `messaging.message.id`; as tags do tópico vão como `taba.topic.tag.<chave>`; os spans de falha e de evento de durabilidade levam `taba.durability_event=true`, para o Collector mantê-los na amostragem por cauda.  
**Nível:** C  
**Testes:**
  - `tests/otlp.rs::messaging_spans_carry_the_semantic_attributes_and_the_topic_tags`
  - `tests/otlp.rs::a_failed_operation_span_carries_the_durability_event_mark`
  - `tests/otlp.rs::a_cluster_write_is_one_trace_with_a_register_and_a_commit_span_per_node`

---

### UC-OPS-044

**Caso:** A amostragem do SDK segue `OTEL_TRACES_SAMPLER` e `OTEL_TRACES_SAMPLER_ARG` (padrão `parentbased_traceidratio`); um `traceparent` recebido com a decisão de amostrar é respeitado.  
**Nível:** I  
**Testes:**
  - `src/config/tests.rs::the_sampler_follows_otel_traces_sampler_and_defaults_to_parentbased_traceidratio`
  - `tests/otlp.rs::a_sampled_traceparent_is_respected_and_the_ratio_sampler_drops_the_rest`
  - `tests/otlp.rs::always_off_exports_no_spans`

---

### UC-OPS-045

**Caso:** O `GET /metrics` do nó e o OTLP funcionam num nó só (perfil de um nó).  
**Nível:** I  
**Testes:**
  - `tests/metrics.rs::metrics_is_the_prometheus_text_of_this_node_only`

---

### UC-OPS-046

**Caso:** `GET /cluster/status` e `/nodes/{nodeId}/metrics`, `/drain`, `/backup`, `/stats/topics` com um token que não é o raiz, e com um `nodeId` desconhecido  
**Então:** `403 auth.forbidden` com `required: "root"`; com o token raiz, o estado do cluster, o texto Prometheus do nó e o estado do drain; um `nodeId` desconhecido é `404 node.not-found`.  
**Nível:** I  
**Testes:**
  - `tests/nodes_api.rs::the_cluster_and_node_routes_need_the_admin_permission_and_an_unknown_node_is_404`

---

### UC-OPS-047

**Caso:** `/nodes/{nodeId}/…` recebido por um nó que é, ou não é, o `nodeId`  
**Então:** O nó que é ele responde com os próprios dados e nada cruza a porta do cluster; senão chama o destino **uma vez** (`node-call`) e devolve a resposta como veio; iniciar o drain de outro nó por qualquer nó drena aquele; um nó drenado continua em `GET /nodes` como `drained` e continua endereçável; um `nodeId` desconhecido não chama ninguém.  
**Nível:** C  
**Testes:**
  - `tests/nodes_api.rs::a_node_answers_for_itself_or_calls_the_node_that_has_the_data_once`

---

### UC-OPS-048

**Caso:** `/nodes/{nodeId}/…` para um nó que não responde  
**Então:** `502 forward.bad-gateway` nomeando o nó, depois de uma única tentativa (sem nova tentativa).  
**Nível:** C  
**Testes:**
  - `tests/nodes_api.rs::a_node_that_does_not_answer_is_a_failure_that_names_it_with_no_retry`

---

### UC-OPS-049

**Caso:** `GET /stats/topics`, `/stats/topics/{topic}` e `/stats/topics/{topic}/groups` por qualquer nó de um cluster  
**Então:** Os números do cluster, completos (12 mensagens publicadas em três nós aparecem como 12 por qualquer nó), com `partial: false` e `missingNodes: []`; `?scope=node` é só aquele nó e os três nós somam o cluster; cada grupo aparece uma vez, com as mensagens de todos os nós.  
**Nível:** I, C  
**Testes:**
  - `tests/nodes_api.rs::the_statistics_are_the_clusters_not_one_nodes`

---

### UC-OPS-050

**Caso:** Um nó não responde a uma leitura consolidada (`/stats/topics…`, `/nodes`, `/cluster/status`)  
**Então:** `200` com `partial: true` e `missingNodes: [{ nodeId, reason }]` (`timeout` ou `unreachable`) nomeando esse nó; os números são os dos outros; quando o nó volta, `partial` é `false` e os números estão completos.  
**Nível:** C  
**Testes:**
  - `tests/nodes_api.rs::a_node_that_does_not_answer_makes_the_consolidated_reads_partial_and_says_which`

---

### UC-OPS-051

**Caso:** `GET /cluster/status` e `GET /cluster/backup` com o token raiz  
**Então:** O `NodeStatus` de cada nó traz `runtime` (`activeRequests`, `rateLimitRejected`, `channelRttP95Seconds`) ao lado de memória e disco; `/cluster/backup` lista o estado do backup em S3 de cada nó com o `nodeId`; sem backup, `422 backup.not-configured`.  
**Nível:** C  
**Testes:**
  - `tests/nodes_api.rs::the_cluster_status_carries_the_load_of_each_node_and_the_backup_is_consolidated`
  - `tests/nodes_api.rs::without_a_backup_the_cluster_backup_route_says_so`

---

### UC-OPS-052

**Caso:** `GET /health/cluster` com o token raiz  
**Então:** o `NodeStatus` de cada nó traz `excludedSince` (desde quando ele grava o log de excluídos) e o `summary` traz `excludedCutoff` (a data de corte do cluster, a mais recente entre os ativos), para o operador saber até onde a retomada confia no log.  
**Nível:** C  
**Testes:**
  - `tests/excluded_log.rs::the_cluster_cut_off_is_the_latest_start_among_the_active_members`

---

### UC-OPS-053

**Caso:** A restauração das vidas anteriores não terminou
**Então:** `GET /health/cluster` mostra a condição `previous-life-pending` (aviso) até a votação fechar ou o operador forçar; o log traz o aviso de restauração com nós ausentes.
**Nível:** C
**Testes:**
  - `src/cluster/health/tests.rs::a_restoration_in_progress_raises_previous_life_pending_as_a_warning`
  - `tests/restore_vote.rs::the_cluster_waits_for_the_expected_nodes_then_the_vote_restores_it_and_releases_the_fifo`
  - `tests/restore_vote.rs::in_strict_mode_the_restoration_stays_held_after_g_until_the_operator_forces_it`

---


## CLR: Contrato das rotas do cluster (DTOs e regras comuns)

### UC-CLR-002

**Caso:** Todo `register`, `commit` e `rollback` leva o `operationId` (GUID v7 do coordenador) e é idempotente por ele. Um registro sem commit nem rollback expira após `write.pending.ttl`.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/members/tests.rs::a_registration_without_commit_or_rollback_expires_and_each_phase_repeats_by_its_operation_id`
  - `src/cluster/protocol/dto_tests.rs::every_phase_of_every_two_phase_call_carries_the_operation_id`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C. A expiração por `write.pending.ttl` só está provada nos registros de nós; nas operações de mensagem falta.

---

### UC-CLR-004

**Caso:** Corpo inválido nas rotas do cluster  
**Então:** `400` `validation.failed`, `validation.required` ou `validation.unknown-field`.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/protocol/dto_tests.rs::an_invalid_body_on_a_cluster_route_is_a_400_with_a_validation_code`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C.

---

### UC-CLR-005

**Caso:** Os DTOs do cluster (`Member`, `MemberTable`, `JoinRequest`, `NodeRegisterRequest`, `NodeUnregisterRequest`, `OperationRef`, `VoteRequest`, `VoteResponse`, `DefinitionProposal`, `DefinitionApply`, `TopicDefinition`, `TokenRecord`, `MessageRegisterRequest`, `VisibilityRegisterRequest`, `AckRegisterRequest`, `TakeRequest`, `TakeResponse`, `MessageRecord`, `IdleResponse`, `LossRecord`, `LossAck`, `RecoverResult`, `StreamEnd`) serializam e desserializam com os campos e tipos documentados, e os valores `null` de `ttl`, `maxDeliveries` e `maxMessageBytes` da `TopicDefinition` são enviados como `null`.  
**Nível:** U  
**Testes:**
  - `src/cluster/protocol/dto_tests.rs::the_cluster_dtos_have_the_documented_fields_and_types`

---

### UC-CLR-006

**Caso:** O DTO `TopicDefinition` é igual ao JSON guardado na tabela `topics`  
**Então:** os campos de `Topic` sem `effective`, `deadLetter` e `source`.  
**Nível:** U  
**Testes:**
  - `src/engine/topics/tests.rs::the_cluster_definition_is_the_topic_json_without_effective_dead_letter_and_source`

---

### UC-CLR-010

**Caso:** Códigos só do cluster  
**Então:** `cluster.not-member`, `cluster.node-frozen`, `cluster.join-unreachable`, `cluster.conflict`, `cluster.wrong-node`, `fifo.misdirected` e `cluster.operation-unknown`.  
**Nível:** U, C  
**Testes:**
  - `src/core/error/tests.rs::the_codes_only_the_cluster_uses_are_in_the_catalog_with_their_statuses`
**Observação:** Só a parte unitária (U) está provada; o nível completo é U, C.

---

### UC-OPS-054

**Caso:** A sondagem dos IPs antigos terminou com nós faltando
**Então:** `GET /health/cluster` mostra a condição `members-missing` (aviso) enquanto a tabela tiver menos membros ativos que a da vida anterior.
**Nível:** C
**Testes:**
  - `src/cluster/health/tests.rs::a_probe_that_ended_with_nodes_missing_raises_members_missing_as_a_warning`
  - `tests/regroup.rs::when_the_probe_time_ends_with_nodes_missing_the_members_missing_condition_shows`

---


### UC-OPS-055

**Caso:** O nó roda o perfil de um nó com algo relaxado (fator 1, TLS desligado ou `auth.dev-token`)
**Então:** `GET /health/cluster` mostra a condição `reduced-profile` (aviso, informativa); `health.single-node-condition=false` a esconde.
**Nível:** U
**Testes:**
  - `src/cluster/health/tests.rs::the_reduced_profile_is_an_informative_warning`

---

### UC-OPS-056

**Caso:** `GET /nodes/{nodeId}/gateways` — e o gêmeo `GET /node/gateways` na porta de operação — diz o que são os gateways de um nó e o que atenderam ([39-gateway.md](39-gateway.md#monitoramento)): uma entrada por protocolo, na ordem `sqs`, `sns`, `amqp`, `kafka`, com `enabled` e `port` vindos da configuração e os contadores `connections`, `connectionsTotal`, `connectionsClosed`, `connectionsRefused`, `requests` e `errors`  
**Então:** um gateway desligado responde `enabled: false` com `port: null` e os contadores em zero; um `nodeId` desconhecido é `404 node.not-found`.  
**Nível:** U, I  
**Testes:**
  - `src/gateway/stats/tests.rs::the_configuration_says_which_gateways_are_on_and_on_which_port`
  - `tests/gateway_sqs.rs::the_gateways_status_says_which_are_on_and_what_they_served`

---

### UC-OPS-057

**Caso:** `operations.allowed-ips` não inclui o IP do orquestrador ou do balanceador que chama as sondas  
**Então:** `/health/live` e `/health/ready` da porta de operação respondem mesmo assim; as outras rotas da porta recebem `403 ops.ip-not-allowed` (D76)  
**Nível:** I  
**Testes:**
  - `tests/operations.rs::the_operations_routes_only_accept_the_allowed_ips`

---

### UC-OPS-058

**Caso:** As condições de tópico e de disco sem configuração  
**Então:** vêm ligadas com padrões (`backlog` 10000 mensagens ou 15 min, `stalled` 5 min, `idle` 1 h, `group-stalled` 5 entregas, `storage-pressure` 1 GB livre), e `0` desliga cada uma (D90)  
**Nível:** U, I  
**Testes:**
  - `src/config/tests.rs::the_conditions_have_thresholds_by_default_and_zero_turns_one_off`
  - `tests/topic_stats.rs::with_the_defaults_a_fifo_group_stuck_on_its_head_is_reported`

---
### UC-OPS-059

**Caso:** Os percentis de latência do cluster (D364)  
**Então:** vêm da soma dos histogramas dos nós (cada nó manda os baldes): um nó lento com poucas mensagens não decide o p50 do tópico inteiro; uma resposta sem os baldes (nó de versão anterior) ainda é lida, e então o percentil é o máximo dos nós.  
**Nível:** U  
**Testes:**
  - `src/http/topic_stats/raw/tests.rs::the_cluster_percentiles_come_from_the_sum_of_the_nodes_histograms`

---
### UC-OPS-060

**Caso:** `/metrics/topics*` da porta de operação na visão do cluster (D364)  
**Então:** por qualquer nó, as 12 mensagens publicadas em três nós aparecem como 12, com `partial: false`; `scope=node` é só aquele nó e os três somam o cluster; o detalhe do tópico junta as listas de grupos de todos os nós, então `groups` (3) e `noisyShare` (4/12) são exatos; `/metrics/topics/{topic}/groups` mostra cada grupo uma vez.  
**Nível:** C  
**Testes:**
  - `tests/nodes_api.rs::the_monitoring_routes_consolidate_the_cluster_and_the_detail_counts_the_groups_exactly`

---
### UC-OPS-061

**Caso:** Uma chamada de consumo respondida sem mensagem (D396)  
**Então:** `emptyReceives` e a sua taxa crescem, com ou sem `waitTime`; uma chamada que entregou ou foi recusada não conta.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::a_consume_call_without_a_message_is_an_empty_receive_and_a_delivery_is_not`
  - `tests/metrics.rs::the_topic_metrics_say_how_many_workers_listen_and_how_many_calls_came_back_empty`

---
### UC-OPS-062

**Caso:** Consumidores em long polling (D396)  
**Então:** `waitingConsumers` é quantos esperam na fila agora; um que é atendido ou vai embora deixa de contar.  
**Nível:** U, I  
**Testes:**
  - `src/engine/messages/tests/stats_events.rs::the_waiting_consumers_are_those_in_long_polling_right_now`
  - `tests/metrics.rs::the_topic_metrics_say_how_many_workers_listen_and_how_many_calls_came_back_empty`

---
### UC-OPS-063

**Caso:** As leituras vazias e os consumidores à espera do cluster (D396)  
**Então:** qualquer nó responde a soma de todos; o que um nó de versão mais antiga envia, sem os campos, conta como zero.  
**Nível:** U, C  
**Testes:**
  - `src/http/topic_stats/raw/tests.rs::the_empty_receives_and_the_waiting_consumers_add_up_and_an_older_node_has_none`
  - `tests/replication.rs::any_node_answers_the_empty_receives_and_the_waiting_consumers_of_the_whole_cluster`

---
### UC-CLR-001

**Caso:** Toda rota `/cluster/*` só aceita quem consta na tabela de membros (`403` `cluster.not-member`), salvo as quatro exceções (UC-SEG-018).  
**Nível:** C  
**Testes:**
  - `tests/mtls.rs::only_members_use_the_cluster_routes_and_the_caller_is_the_connection_ip_not_a_header`

---

### UC-CLR-007

**Caso:** `GET /cluster/topics/{id}/idle` responde `IdleResponse` (`topicId`, `idleSeconds`, `sinceStart`); tópico desconhecido  
**Então:** `404` `topic.not-found`.  
**Nível:** C  
**Testes:**
  - `tests/volatile_cluster.rs::the_idle_route_answers_a_duration_and_says_when_it_counts_from_the_start`

---

### UC-CLR-009

**Caso:** `GET /cluster/status` devolve o `NodeStatus`; não existe `GET /cluster/metrics` (cada nó expõe as próprias métricas).  
**Nível:** C  
**Testes:**
  - `tests/conditions.rs::every_node_answers_its_status_and_a_healthy_cluster_reports_ok`

---

### UC-CLR-011

**Caso:** O lote de operações sobre mensagens (`BatchRequest`/`BatchReply`, protobuf) volta como foi para cada tipo de operação e de fase, com o corpo de cada mensagem byte a byte (os 256 valores e quebras de linha), o contexto de rastro de cada item, e um campo que uma versão futura acrescente é ignorado; um corpo que não é um lote, ou uma resposta que não é de lote, é recusado, e um item de tipo desconhecido é erro só desse item; o corpo de uma mensagem decodificada não mantém vivo o buffer do lote
**Nível:** U
**Testes:**
  - `src/cluster/protocol/wire/tests.rs::every_operation_of_a_batch_comes_back_as_it_went`
  - `src/cluster/protocol/wire/tests.rs::a_body_with_every_byte_value_and_line_breaks_is_kept_byte_for_byte`
  - `src/cluster/protocol/wire/tests.rs::a_decoded_body_does_not_keep_the_batch_alive`
  - `src/cluster/protocol/wire/tests.rs::an_empty_batch_is_valid_and_has_no_items`
  - `src/cluster/protocol/wire/tests.rs::a_body_that_is_not_a_batch_is_an_error_of_the_whole_call`
  - `src/cluster/protocol/wire/tests.rs::an_item_of_an_unknown_kind_is_an_error_of_that_item_only`
  - `src/cluster/protocol/wire/tests.rs::a_field_a_later_version_adds_is_ignored`
  - `src/cluster/protocol/wire/tests.rs::the_trace_context_of_each_item_travels_with_it`
  - `src/cluster/protocol/wire/tests.rs::the_results_come_back_in_order_with_the_error_of_each_item`
  - `src/cluster/protocol/wire/tests.rs::a_reply_that_is_not_a_batch_reply_is_refused`
  - `src/cluster/protocol/wire/tests.rs::a_request_that_is_not_a_message_operation_goes_out_as_an_unspecified_item`
  - `src/cluster/protocol/wire/tests.rs::the_bytes_of_a_batch_are_the_golden_vector`

---

### UC-CLR-012

**Caso:** `POST /cluster/batch` num nó real responde um resultado por item em ordem (o erro de um item não toca os outros, e um item ilegível é erro próprio), aceita um lote vazio, recusa `application/json` (`415`), um corpo que não é um lote (`400`) e um lote acima de `cluster.batch.max-items` (`413`), e as rotas de uma operação (incluindo o `take` e o repasse da FIFO) respondem `404 route.not-found`; um `take` e um repasse da FIFO são itens com resultado próprio
**Nível:** I
**Testes:**
  - `tests/batch.rs::the_batch_route_answers_one_result_per_item_and_an_error_in_one_does_not_touch_the_others`
  - `tests/batch.rs::the_batch_route_refuses_what_is_not_protobuf_and_what_is_not_a_batch`
  - `tests/batch.rs::a_batch_with_more_items_than_the_limit_is_refused_whole`
  - `tests/batch.rs::a_take_and_a_fifo_publication_are_items_of_the_batch_with_a_result_of_their_own`

---


## CFG: Configuração e validações de partida

### UC-CFG-001

**Caso:** Todo parâmetro pode ser definido por variável de ambiente com o prefixo `TABA_` e a chave em maiúsculas com `.` e `-` trocados por `_` (`topics.distributor.max-targets` → `TABA_TOPICS_DISTRIBUTOR_MAX_TARGETS`).  
**Nível:** U  
**Testes:**
  - `src/config/params/tests.rs::env_name_follows_the_documented_rule`

---

### UC-CFG-002

**Caso:** Os valores padrão documentados valem quando o parâmetro não é definido (por exemplo `replication.factor` 3, `write.quorum` 2 em rf 3, `delivery.visibility-timeout.default` 120, `delivery.max-messages.default` 10, `retention.ttl.default` 14 dias, `retention.max-deliveries.default` 10, `fifo.dedup.window` 300 s, `cluster.vote.quorum-percent` 51, `cluster.vote.min-voters` 2).  
**Nível:** U  
**Testes:**
  - `src/config/tests.rs::documented_defaults_apply_when_nothing_is_set`
  - `src/config/tests.rs::quorum_defaults_to_the_majority_of_the_replication_factor`

---

### UC-CFG-003

**Caso:** **Sem limite** significa que o teto não existe enquanto a variável não for definida (`topics.distributor.max-targets`, `topics.volatile.max-count`).  
**Nível:** U, I  
**Testes:**
  - `src/config/tests.rs::without_limit_means_the_ceiling_does_not_exist_until_set`

---

### UC-CFG-004

**Caso:** O nó não sobe, com mensagem explícita, em cada um destes casos  
**Então:** portas repetidas ou ocupadas; `cluster.entry-address` ausente em produção; `auth.enabled=true` sem token raiz, ou token raiz curto; `auth.root-token-file` ou `cluster.tls.dir` definido que não existe; pasta de certificados sem par válido; `operations.port` ocupada ou `operations.allowed-ips` inválida; `write.quorum` fora de 1 a `replication.factor` (recusado na validação); `storage.dir` que não pode ser criado ou gravado.  
**Nível:** I  
**Testes:**
  - `tests/startup.rs::an_occupied_api_port_stops_startup_naming_the_port`
  - `tests/startup.rs::an_occupied_cluster_port_stops_startup_in_production`
  - `tests/startup.rs::a_storage_dir_that_cannot_be_created_stops_startup`

---

### UC-CFG-005

**Caso:** `message.max-bytes` não pode passar de `message.hard-limit`.  
**Nível:** U  
**Testes:**
  - `src/config/tests.rs::default_message_size_cannot_pass_the_hard_limit`

---

### UC-CFG-008

**Caso:** Valor de configuração com tipo inválido (texto onde se espera número, por exemplo) impede a partida com mensagem que nomeia o parâmetro.  
**Nível:** U  
**Testes:**
  - `src/config/source/tests.rs::invalid_value_names_the_parameter_and_its_variable`
  - `src/config/tests.rs::wrong_type_stops_startup_naming_the_parameter`

---

### UC-CFG-009

**Caso:** A precedência é  
**Então:** variável de ambiente, depois o arquivo `.yml`, depois o padrão da tabela. Uma variável vazia vale como não definida.  
**Nível:** U  
**Testes:**
  - `src/config/source/tests.rs::environment_wins_over_file_and_file_over_default`
  - `src/config/source/tests.rs::empty_environment_value_counts_as_unset`

---

### UC-CFG-010

**Caso:** Um caminho de arquivo informado (`--config` ou `TABA_CONFIG_FILE`) que não existe impede a partida, com o caminho na mensagem; o caminho padrão (`/etc/taba/taba.yml`) ausente não impede.  
**Nível:** U  
**Testes:**
  - `src/config/tests.rs::an_explicit_config_file_that_does_not_exist_stops_startup`

---

### UC-CFG-011

**Caso:** Chave desconhecida no arquivo `.yml` impede a partida, com o nome da chave na mensagem; variável `TABA_*` desconhecida só gera um aviso no log.  
**Nível:** U  
**Testes:**
  - `src/config/source/tests.rs::unknown_yaml_key_is_rejected_by_name`
  - `src/config/source/tests.rs::unknown_taba_variable_becomes_a_warning`

---

### UC-CFG-012

**Caso:** Duração sem unidade é recusada (`60`); com `ms`, `s`, `m`, `h` ou `d` vale. Tamanho usa unidades binárias (`5MB` são 5.242.880 bytes) e aceita um número sozinho como bytes.  
**Nível:** U  
**Testes:**
  - `src/config/source/tests.rs::durations_need_a_unit`
  - `src/config/source/tests.rs::sizes_are_binary_and_accept_plain_bytes`

---

### UC-CFG-013

**Caso:** Os parâmetros `cluster.restore.*` (`grace` 5m, `strict` false, `clock-slack` 5s, `probe.timeout` 2h, `probe.interval` 10s) e os limites do log de excluídos (`storage.excluded.max-size` 100MB e `storage.excluded.max-age` 24h) têm padrão; `grace` ou `probe.interval` zerados, `probe.timeout` menor que `probe.interval` e os dois limites do log zerados são problemas de validação; um valor de tipo errado é recusado na leitura  
**Então:** o nó não sobe com valores inválidos e mostra a chave.  
**Nível:** U  
**Testes:**
  - `src/config/tests.rs::the_restore_parameters_have_defaults_and_invalid_values_stop_the_start`
  - `src/config/tests.rs::the_limits_of_the_excluded_log_have_defaults_and_invalid_values_stop_the_start`

---


### UC-CFG-014

**Caso:** `cluster.tls.enabled=false` e `auth.dev-token` só valem com `replication.factor=1`; `auth.dev-token` com menos de 32 caracteres é recusado; com fator 1 o `cluster.entry-address` deixa de ser obrigatório
**Então:** o nó não parte com o valor recusado e mostra a chave; o padrão continua o de produção (TLS ligado, entrada obrigatória).
**Nível:** U
**Testes:**
  - `src/config/tests.rs::the_one_node_profile_needs_no_entry_address_and_relaxes_only_with_factor_one`

---

### UC-CFG-015

**Caso:** Uma configuração ainda define uma chave removida (`mode`, `development.resume-on-start`, ou uma das três que nunca tiveram efeito: `cluster.sync.stream.max-line-bytes`, `cluster.sync.stream.idle-timeout`, `stats.topics.cache-ttl`)  
**Então:** o nó sobe, com um aviso no log que nomeia as chaves  
**Nível:** U  
**Testes:**
  - `src/config/tests.rs::the_removed_development_parameters_only_warn`
  - `src/config/tests.rs::the_keys_that_never_had_an_effect_are_ignored_with_a_warning`

---

## BKP: Backup opcional em S3

### UC-BKP-001

**Caso:** Sem `backup.s3.bucket` o recurso **não existe**  
**Então:** o nó é o de sempre e `GET /node/backup`, `POST /node/backup/flush` e `POST /cluster/backup/flush` respondem `422` `backup.not-configured`. Com o bucket configurado mas o **S3 fora do ar na partida**, o nó **sobe com aviso** e o cluster funciona como sem o backup (o recurso liga sozinho quando o S3 volta).  
**Nível:** I, C  
**Testes:**
  - `src/engine/messages/tests/backup.rs::without_a_backup_nothing_is_told_and_a_missing_body_is_still_a_loss`
  - `tests/backup.rs::with_s3_down_at_start_the_nodes_start_with_a_warning_and_the_cluster_works`
  - `tests/backup.rs::without_a_bucket_the_backup_does_not_exist_and_its_routes_say_so`
  - `tests/s3_store.rs::an_unreachable_s3_is_an_error_the_caller_can_swallow_not_a_panic`

---

### UC-BKP-002

**Caso:** A configuração `backup.*` tem os padrões documentados (`delay` 60 s, `meta.interval` 60 s, segmento de 8 MB, 5000 mensagens ou 60 s, batimento 15 s, `dead-after` 60 s, `drain.timeout` 30 s, evicção 85/70/90); as credenciais são **opcionais** (sem elas vale a cadeia padrão da AWS); `endpoint` liga o `path-style`; o segredo nunca aparece em `Debug`; valores contraditórios impedem a partida.  
**Nível:** U  
**Testes:**
  - `src/cluster/backup/tests.rs::the_backup_rules_come_from_the_configuration_with_the_documented_defaults`
  - `src/cluster/backup/tests.rs::the_example_configuration_files_are_valid`
  - `src/cluster/backup/tests.rs::the_s3_settings_follow_the_endpoint_and_the_credentials_are_optional`

---

### UC-BKP-003

**Caso:** O depósito de objetos (`ObjectStore`) faz `put`, `get`, `get_range`, `get_suffix`, `list` e `delete`, e a escrita condicional (`If-None-Match`, `If-Match`), tanto no fake em memória quanto no cliente do S3 (contra um S3 em HTTP); um `404` é "não existe", um `412` é "a condição falhou", e o S3 inacessível é um erro que o chamador engole. **O S3 nunca entra no caminho da publicação:** com ele fora do ar a publicação e o consumo seguem, e o `outbox` guarda os IDs até ele voltar.  
**Nível:** U, C  
**Testes:**
  - `src/storage/backup/store/tests.rs::a_store_without_conditional_writes_says_so_and_one_that_is_down_fails`
  - `src/storage/backup/store/tests.rs::conditional_writes_create_once_and_replace_only_the_known_version`
  - `src/storage/backup/store/tests.rs::the_memory_store_does_what_the_object_store_trait_promises`
  - `tests/backup.rs::when_the_primary_dies_the_new_primary_sends_what_was_still_pending`
  - `tests/s3_store.rs::the_s3_client_does_what_the_object_store_contract_says_against_an_s3_server`

---

### UC-BKP-004

**Caso:** O prefixo base (`backup.s3.prefix`) vai na frente de **todas** as chaves e fica fora das listagens; vazio, nada muda.  
**Nível:** U, C  
**Testes:**
  - `src/storage/backup/store/tests.rs::the_base_prefix_goes_in_front_of_every_key_and_out_of_the_listing`
  - `tests/s3_store.rs::the_base_prefix_is_a_folder_in_the_bucket`

---

### UC-BKP-005

**Caso:** Os nomes dos objetos seguem o desenho  
**Então:** `topics/<tópico>.json`, `tokens/<id>.json`, `nodes/<id>.json`, `messages/<tópico>/<topicId>/<primeiroId>_<escritor>_<seq>.seg`, `journal/…/<instante>_<escritor>_<seq>.jrn`; o `topicId` no caminho impede que um tópico recriado ressuscite mensagens do antigo.  
**Nível:** U  
**Testes:**
  - `src/storage/backup/keys/tests.rs::segments_of_a_recreated_topic_do_not_share_a_prefix_with_the_old_one`
  - `src/storage/backup/keys/tests.rs::the_key_layout_follows_the_documented_one`

---

### UC-BKP-006

**Caso:** O **segmento** termina num rodapé-índice (id, deslocamento, tamanho)  
**Então:** dá para ler o rodapé do fim do objeto sem baixá-lo (pedindo mais se o rodapé é maior que o palpite) e uma só mensagem por `Range`; lixo é recusado.  
**Nível:** U  
**Testes:**
  - `src/storage/backup/segment/tests.rs::a_segment_round_trips_with_its_footer_index`
  - `src/storage/backup/segment/tests.rs::a_short_tail_asks_for_the_whole_footer_and_garbage_is_refused`
  - `src/storage/backup/segment/tests.rs::metadata_survives_the_conversion_both_ways`
  - `src/storage/backup/segment/tests.rs::one_message_is_read_by_range_without_downloading_the_segment`

---

### UC-BKP-007

**Caso:** O **diário** guarda o último estado de cada mensagem alterada (contador, prazo, recibo, dead-letter) ou a remoção; o estado do diário sobrescreve o da cópia do segmento; um diário ilegível é um erro, não um pânico.  
**Nível:** U  
**Testes:**
  - `src/storage/backup/journal/tests.rs::a_broken_journal_is_an_error_not_a_panic`
  - `src/storage/backup/journal/tests.rs::a_journal_round_trips_states_and_removals`
  - `src/storage/backup/journal/tests.rs::a_state_record_overwrites_the_delivery_fields_of_the_segment_copy`

---

### UC-BKP-008

**Caso:** O `_backup.db` guarda o `outbox` (só IDs, do mais antigo ao mais novo, sem repetir), as referências das mensagens salvas, os segmentos que o nó gravou com quantas mensagens vivas, e o contador de sequência (que sobrevive ao reinício).  
**Nível:** U  
**Testes:**
  - `src/storage/backup/db/tests.rs::a_segment_is_reported_dead_only_when_its_last_message_dies`
  - `src/storage/backup/db/tests.rs::committing_a_segment_records_the_references_and_empties_the_outbox`
  - `src/storage/backup/db/tests.rs::sequence_numbers_never_repeat_and_a_topic_can_be_forgotten`
  - `src/storage/backup/db/tests.rs::the_outbox_keeps_only_ids_and_hands_them_out_oldest_first`

---

### UC-BKP-009

**Caso:** O **commit** de uma mensagem só insere uma linha no `outbox`  
**Então:** o motor apenas avisa o backup (`stored`) e **nunca espera o S3**.  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/backup.rs::publishing_only_tells_the_backup_and_never_waits_for_it`
  - `src/storage/backup/db/tests.rs::the_outbox_keeps_only_ids_and_hands_them_out_oldest_first`
  - `tests/backup.rs::a_message_consumed_before_the_delay_never_reaches_s3_and_the_rest_does`
  - `tests/backup.rs::publishing_never_waits_for_s3_and_the_outbox_keeps_the_ids_while_it_is_down`

---

### UC-BKP-010

**Caso:** A mensagem confirmada e consumida **antes de `backup.delay`** nunca vai ao S3 (sai do `outbox` sem gerar upload); as que passam da janela sobem.  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::a_message_consumed_before_the_delay_never_reaches_s3_and_the_rest_does`

---

### UC-BKP-011

**Caso:** O segmento fecha pelo que vier primeiro  
**Então:** tamanho, **quantidade de mensagens** ou idade (`backup.segment.*`).  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::a_message_consumed_before_the_delay_never_reaches_s3_and_the_rest_does`
  - `tests/backup.rs::a_segment_closes_by_message_count_before_it_gets_old`

---

### UC-BKP-012

**Caso:** Só **depois do PUT confirmar** as linhas do lote saem do `outbox` e ganham referência; o S3 que falha deixa tudo como está, e o envio tenta de novo quando ele volta.  
**Nível:** U, C  
**Testes:**
  - `src/storage/backup/db/tests.rs::committing_a_segment_records_the_references_and_empties_the_outbox`
  - `tests/backup.rs::a_message_consumed_before_the_delay_never_reaches_s3_and_the_rest_does`
  - `tests/backup.rs::publishing_never_waits_for_s3_and_the_outbox_keeps_the_ids_while_it_is_down`

---

### UC-BKP-013

**Caso:** O estado mutável vai num **diário** a cada `backup.meta.interval`, só o último estado de cada mensagem; uma entrega é uma mudança de estado e um **ack é uma remoção** (nunca se apaga uma mensagem solta do bucket). Só entram no diário as mensagens já salvas, e a que morre **durante o upload** do segmento dela entra como remoção.  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/backup.rs::a_delivery_is_a_state_change_and_an_ack_is_a_removal`
  - `src/storage/backup/db/tests.rs::a_message_that_died_during_the_upload_is_not_alive_and_is_journaled_as_removed`
  - `src/storage/backup/db/tests.rs::only_saved_messages_enter_the_journal_and_a_death_is_a_removal`
  - `tests/backup.rs::the_journal_keeps_the_last_state_and_an_ack_is_a_removal_that_empties_the_segment`

---

### UC-BKP-014

**Caso:** O primário apaga um segmento do bucket **somente quando todas as mensagens dele morreram** (ack, `ttl`, dead-letter); parcialmente morto, fica.  
**Nível:** U, C  
**Testes:**
  - `src/storage/backup/db/tests.rs::a_message_that_died_during_the_upload_is_not_alive_and_is_journaled_as_removed`
  - `src/storage/backup/db/tests.rs::a_segment_is_reported_dead_only_when_its_last_message_dies`
  - `tests/backup.rs::the_journal_keeps_the_last_state_and_an_ack_is_a_removal_that_empties_the_segment`

---

### UC-BKP-015

**Caso:** **Todas** as filas entram no backup  
**Então:** as voláteis e as dead-letter também.  
**Nível:** C  
**Testes:**
  - `src/engine/messages/tests/backup.rs::a_message_that_goes_to_the_dead_letter_is_removed_from_the_queue_and_stored_in_the_other`
  - `tests/backup.rs::volatile_queues_and_dead_letters_are_backed_up_too`

---

### UC-BKP-016

**Caso:** A definição de tópico é gravada pelo **nó gestor** em `topics/<nome>.json`; com o S3 fora do ar a alteração **vale mesmo assim** (nunca é recusada) e é regravada quando ele volta.  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::definitions_and_tokens_go_to_the_bucket_and_a_failure_never_refuses_the_change`

---

### UC-BKP-017

**Caso:** A remoção de tópico grava uma **lápide** na definição e apaga, em segundo plano, os segmentos e diários do `topicId`.  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::removing_a_topic_leaves_a_tombstone_and_clears_its_messages_from_the_bucket`

---

### UC-BKP-018

**Caso:** Cada token vai num `tokens/<id>.json` com o hash salgado (**nunca o segredo**); a revogação apaga o objeto.  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::definitions_and_tokens_go_to_the_bucket_and_a_failure_never_refuses_the_change`
  - `tests/backup.rs::tokens_go_to_the_bucket_one_file_each_and_a_revoked_token_disappears`

---

### UC-BKP-019

**Caso:** Cada nó grava `nodes/<id>.json` com id, ips, porta, estado e um `seq` que cresce a cada batimento; ao sair limpo (drain) remove o próprio arquivo e para de bater.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/backup/tests.rs::the_node_writes_its_own_heartbeat_with_a_growing_sequence`
  - `tests/backup.rs::every_node_beats_in_the_bucket_with_a_growing_sequence_and_leaves_on_drain`

---

### UC-BKP-020

**Caso:** Quem observa **não compara horários**  
**Então:** guarda o ETag de cada batimento e o instante (monotônico) em que ele mudou; o nó está **morto** quando o ETag não muda por `backup.dead-after`, e um arquivo visto pela primeira vez conta como fresco; sem arquivo, o nó está morto; com o S3 ilegível o resultado é **desconhecido** (vale o comportamento sem o backup).  
**Nível:** U  
**Testes:**
  - `src/cluster/backup/tests.rs::a_heartbeat_is_fresh_while_its_etag_changes_and_dead_when_it_stops`
  - `src/cluster/backup/tests.rs::a_node_without_a_file_is_dead_and_an_unreadable_bucket_says_nothing`
  - `tests/backup.rs::an_unreachable_node_with_a_fresh_heartbeat_is_not_excluded_until_the_heartbeat_expires`

---

### UC-BKP-021

**Caso:** Um nó **inalcançável com batimento fresco** está vivo em outra partição  
**Então:** a votação **não o exclui** até o batimento vencer; ao vencer, é excluído.  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::an_unreachable_node_with_a_fresh_heartbeat_is_not_excluded_until_the_heartbeat_expires`

---

### UC-BKP-022

**Caso:** **Três de cinco** nós caem ao mesmo tempo  
**Então:** os dois sobreviventes excluem os mortos depois de o batimento vencer, e as mensagens que só existiam nos mortos são **buscadas no S3** (só vira perda se o S3 também não tiver).  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::after_a_crash_the_survivor_waits_for_the_heartbeats_to_expire_and_restores`
  - `tests/backup.rs::three_of_five_nodes_fall_and_the_survivors_find_the_missing_messages_in_s3`

---

### UC-BKP-023

**Caso:** O nó que sobe e **não acha ninguém** batendo (todos vencidos) é o **sobrevivente único**  
**Então:** começa um cluster de um nó e restaura. Um sobrevivente **em execução** exclui os mortos sozinho, mesmo abaixo de `cluster.vote.min-voters`.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/backup/tests.rs::a_node_with_no_cluster_in_the_bucket_only_starts_alone_if_it_is_the_first_or_the_stop_list_says_so`
  - `src/cluster/backup/tests.rs::the_verdict_tells_a_live_cluster_from_a_dead_one_from_an_empty_bucket`
  - `tests/backup.rs::a_planned_stop_flushes_everything_and_the_next_start_restores_the_cluster`
  - `tests/backup.rs::a_single_survivor_excludes_the_dead_even_below_the_minimum_of_voters`
  - `tests/backup.rs::after_a_crash_the_survivor_waits_for_the_heartbeats_to_expire_and_restores`

---

### UC-BKP-024

**Caso:** Se algum nó `member` bate no bucket, o nó que sobe **não está sozinho** e segue pelo caminho normal; um nó que também está subindo (`joining`) não prova que o cluster existe; sem rastro de cluster, só `first-node` (ou a lista da parada) autoriza começar sozinho.  
**Nível:** U  
**Testes:**
  - `src/cluster/backup/tests.rs::a_node_with_no_cluster_in_the_bucket_only_starts_alone_if_it_is_the_first_or_the_stop_list_says_so`
  - `src/cluster/backup/tests.rs::only_one_survivor_gets_the_restore_lock_and_the_other_waits_as_a_normal_node`
  - `src/cluster/backup/tests.rs::the_verdict_tells_a_live_cluster_from_a_dead_one_from_an_empty_bucket`

---

### UC-BKP-025

**Caso:** Dois restauradores ao mesmo tempo  
**Então:** a **trava** `restore/lock.json` (criada com `If-None-Match`) dá a vitória a um só; o outro espera e entra como nó normal; a trava vence por `backup.restore.lock-ttl` se o titular some. Num S3 **sem escrita condicional** o nó avisa que a trava não é segura e segue.  
**Nível:** U  
**Testes:**
  - `src/cluster/backup/tests.rs::only_one_survivor_gets_the_restore_lock_and_the_other_waits_as_a_normal_node`
  - `src/cluster/backup/tests.rs::without_conditional_writes_the_lock_is_unsafe_but_the_node_still_starts`
  - `src/storage/backup/store/tests.rs::a_store_without_conditional_writes_says_so_and_one_that_is_down_fails`
  - `tests/s3_store.rs::conditional_writes_use_if_none_match_and_if_match_and_a_412_is_not_an_error`

---

### UC-BKP-026

**Caso:** A restauração devolve definições, tokens (menos os vencidos) e mensagens  
**Então:** segmentos mais o último estado do diário; as mensagens que o diário removeu são descartadas.  
**Nível:** U, C  
**Testes:**
  - `src/cluster/backup/restore.rs::the_last_journal_state_wins_and_removals_drop_the_message`
  - `tests/backup.rs::a_planned_stop_flushes_everything_and_the_next_start_restores_the_cluster`
  - `tests/backup.rs::after_a_crash_the_survivor_waits_for_the_heartbeats_to_expire_and_restores`

---

### UC-BKP-027

**Caso:** A limpeza de `nodes/` apaga só os arquivos de ids que **não são membros** e cujo batimento **venceu**; um arquivo fresco nunca é apagado (pode ser um nó vivo em outra partição).  
**Nível:** U  
**Testes:**
  - `src/cluster/backup/tests.rs::cleaning_nodes_removes_only_dead_files_of_nodes_that_are_not_in_the_cluster`

---

### UC-BKP-028

**Caso:** Com o disco acima de 85% o nó apaga o `.body` das mensagens que já têm referência no bucket, até 70%; a linha em `_topic.db` fica.  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::a_full_disk_evicts_the_bodies_already_in_s3_and_reading_one_goes_back_to_the_bucket`

---

### UC-BKP-029

**Caso:** A leitura de uma mensagem cujo corpo foi evictado busca o corpo no segmento por `Range`; sem o backup, o corpo sumido continua sendo perda.  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/backup.rs::a_body_the_eviction_removed_from_disk_comes_back_from_the_backup`
  - `tests/backup.rs::a_full_disk_evicts_the_bodies_already_in_s3_and_reading_one_goes_back_to_the_bucket`

---

### UC-BKP-030

**Caso:** Durante o flush e o drain, ao chegar a 90% a passagem da memória para o disco **pausa** até a evicção liberar espaço (no máximo `backup.drain.timeout`).  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/backup.rs::the_drain_asks_the_backup_before_each_memory_to_disk_write`
  - `tests/backup.rs::at_ninety_percent_the_memory_to_disk_pass_pauses_until_the_disk_has_room`

---

### UC-BKP-031

**Caso:** O **drain** manda ao S3, com prioridade, tudo o que está em disco e o `outbox` **antes** de o nó sair do cluster; o nó só chega a `drained` depois do envio (ou do prazo) e remove o próprio batimento.  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::a_planned_stop_flushes_everything_and_the_next_start_restores_the_cluster`

---

### UC-BKP-032

**Caso:** `POST /node/backup/flush` faz memória → disco, disco → S3 e `outbox` → S3, **sem desregistrar nem parar o nó**, e responde um relatório (`complete`).  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::the_node_flush_sends_everything_without_stopping_the_node`

---

### UC-BKP-033

**Caso:** `POST /cluster/backup/flush` repassa a todos os nós e junta as respostas; um nó lento aparece como pendente.  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::the_cluster_flush_asks_every_node_and_a_slow_one_shows_up_as_pending`

---

### UC-BKP-034

**Caso:** `POST /cluster/stop` faz o drain em **todos** os nós e o coordenador grava `cluster/stop.json` com os nós vivos e a ordem em que pararam; com o S3 indisponível ainda faz o drain em disco e responde com **aviso** de que o backup não foi enviado.  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::a_planned_stop_flushes_everything_and_the_next_start_restores_the_cluster`
  - `tests/backup.rs::with_s3_down_the_stop_still_drains_every_node_and_warns_that_the_backup_was_not_sent`

---

### UC-BKP-035

**Caso:** **Iniciar o cluster** é subir os processos  
**Então:** a restauração acontece sozinha, o primeiro nó usa a lista da parada para não esperar o prazo de morte, a trava e a lista são soltas ao fim. Uma queda (sem lista) espera o prazo de `backup.dead-after`.  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::a_planned_stop_flushes_everything_and_the_next_start_restores_the_cluster`

---

### UC-BKP-036

**Caso:** O primário avisa as réplicas, em lote, de quais mensagens já estão no bucket; a réplica só guarda a referência do que ela tem; a mensagem que morre numa réplica esquece a referência sem tocar no diário nem na contagem do segmento (são do dono).  
**Nível:** U, C  
**Testes:**
  - `src/storage/backup/db/tests.rs::a_replica_keeps_the_reference_but_never_the_journal_or_the_segment_count`
  - `tests/backup.rs::the_primary_tells_the_replicas_which_messages_are_already_in_the_bucket`

---

### UC-BKP-037

**Caso:** Quando o primário morre ou deixa de ser o dono, o **herdeiro adota** o que ainda não está no bucket e o envia depois de `backup.delay`; o antigo dono esquece.  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/backup.rs::a_replica_becomes_the_owner_and_adopts_and_the_old_owner_releases`
  - `tests/backup.rs::when_the_primary_dies_the_new_primary_sends_what_was_still_pending`

---

### UC-BKP-038

**Caso:** `GET /node/backup` mostra o estado do backup (S3 no ar, fila de envio, segmentos, o que ainda falta  
**Então:** `pending`).  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::the_cluster_flush_asks_every_node_and_a_slow_one_shows_up_as_pending`

---

### UC-BKP-039

**Caso:** Com o S3 fora do ar na parada o envio **não bloqueia para sempre**  
**Então:** passado `backup.drain.timeout` o nó termina o drain mesmo assim.  
**Nível:** C  
**Testes:**
  - `tests/backup.rs::with_s3_down_the_stop_still_drains_every_node_and_warns_that_the_backup_was_not_sent`

---

### UC-BKP-040

**Caso:** Um nó só (perfil de um nó) é dono de tudo e também faz o backup.  
**Nível:** I  
**Testes:**
  - `tests/backup.rs::a_single_node_owns_everything_and_backs_up_too`

---

### UC-BKP-041

**Caso:** Um nó termina de restaurar suas vidas e o S3 guarda mensagens vivas dos blocos de que ele é **primário** e que ninguém tem
**Então:** a varredura as traz de volta pelo caminho da restauração (tópico, mortos, quórum) e as deixa disponíveis; o que o nó já tem é pulado, e uma segunda passada não acrescenta nada.
**Nível:** C
**Testes:**
  - `tests/scan_s3.rs::the_scan_brings_back_the_messages_of_the_bucket_that_no_node_has`

---

### UC-BKP-042

**Caso:** O S3 guarda uma mensagem que o diário já registra como removida, ou que não tem remoção no diário mas que o log de excluídos do nó diz que morreu
**Então:** a varredura a descarta nos dois casos: o S3 não é prova de vida e não alarga a janela do log.
**Nível:** C
**Testes:**
  - `tests/scan_s3.rs::the_scan_discards_what_the_journal_removed_and_what_the_log_says_is_dead`

---

### UC-BKP-043

**Caso:** O S3 não responde na partida
**Então:** a varredura é pulada com um aviso e o nó segue só com o disco, servindo normalmente.
**Nível:** C
**Testes:**
  - `tests/scan_s3.rs::with_s3_down_the_scan_is_skipped_and_the_node_goes_on_with_its_disk`

---

### UC-BKP-044

**Caso:** A varredura consulta o diário de um tópico
**Então:** lê o diário **uma vez por tópico** e o guarda para a passada seguinte (a consulta distingue "removida" de "não encontrada" porque só o que o diário remove sai do conjunto).
**Nível:** C
**Testes:**
  - `tests/scan_s3.rs::the_scan_reads_the_journal_of_a_topic_once_and_keeps_it_for_the_next_pass`

---

### UC-BKP-045

**Caso:** O balde do S3 responde devagar durante a varredura da partida
**Então:** só as filas **FIFO** esperam (a passada que as segura inclui a varredura, e o aviso de "terminei" só sai no fim dela); o resto do cluster fica disponível, a fila comum publica e entrega, e quando o balde responde a varredura termina, o cluster fica restaurado e a FIFO é liberada.
**Nível:** C
**Testes:**
  - `tests/cold_start.rs::a_slow_bucket_holds_only_the_fifo_queues_the_rest_of_the_cluster_is_available`

---

### UC-BKP-046

**Caso:** Um membro sai e um nó procura no balde o que deveria guardar, logo depois de uma mensagem de um segmento ser confirmada e antes de o journal chegar ao balde
**Então:** a mensagem **não volta**: o log de excluídas do nó diz que ela está morta, então ela não é entregue de novo e os acks seguintes não são recusados por falta de quórum.
**Nível:** C
**Testes:**
  - `tests/backup.rs::a_message_acked_before_the_journal_reaches_the_bucket_does_not_come_back_from_s3`

---

## CHS: Caos com histórico verificado

### UC-CHS-001

**Caso:** Um cluster de três nós leva uma sequência de falhas sorteada de uma semente (um nó isolado, um par cortado nos dois sentidos ou em um só, respostas perdidas, 40% de perda em um enlace, 15 ms de atraso, um nó mudo, o relógio de parede saltando 8 s, uma de cada vez) enquanto clientes publicam numa fila comum e numa fila FIFO com três grupos, consomem e dão ack  
**Então:** depois de curadas as falhas e esvaziadas as filas, o histórico gravado não tem violação de I1 (sem perda), I2 (sem fantasma), I3 (ack definitivo), I4 (ordem FIFO e um só armazenamento) nem I6 (toda perda declarada) ([37-garantias.md](37-garantias.md)); a rodada também prova que fez algo (mensagens confirmadas e entregues), e as falhas seguem além do número delas (12) até uma publicação ser confirmada. A mesma semente sorteia as mesmas falhas; `TABA_CHAOS_SEEDS=de..até` varre uma faixa de sementes (a rodada noturna)  
**Nível:** C  
**Testes:**
  - `tests/chaos.rs::seed_1_keeps_the_guarantees`
  - `tests/chaos.rs::seed_2_keeps_the_guarantees`
  - `tests/chaos.rs::seed_3_keeps_the_guarantees`
  - `tests/chaos.rs::seed_4_keeps_the_guarantees`
  - `tests/chaos.rs::a_range_of_seeds_keeps_the_guarantees`

---

### UC-CHS-002

**Caso:** O verificador do histórico recebe um histórico que quebra uma garantia (uma publicação confirmada nunca entregue e não declarada, uma entrega que ninguém publicou, uma entrega depois de um ack `204`, um grupo FIFO fora de ordem ou guardado duas vezes)  
**Então:** ele aponta a violação com o código da garantia (`I1/I6`, `I2`, `I3`, `I4`); um histórico limpo, uma perda declarada e uma publicação indeterminada que foi entregue não são violações; o nemesis sorteia as mesmas falhas da mesma semente  
**Nível:** U  
**Testes:**
  - `tests/chaos.rs::a_clean_history_has_no_violation`
  - `tests/chaos.rs::a_confirmed_publication_never_delivered_is_a_loss_unless_declared`
  - `tests/chaos.rs::a_delivery_without_a_publication_is_a_phantom`
  - `tests/chaos.rs::a_message_delivered_after_its_ack_is_a_violation`
  - `tests/chaos.rs::a_group_delivered_out_of_order_or_stored_twice_is_a_violation`
  - `tests/chaos.rs::the_same_seed_draws_the_same_faults`

---

### UC-CHS-003

**Caso:** Um teste programa uma falha de rede: um corte em um sentido só, respostas que se perdem depois de a chamada rodar, perda num enlace sorteada de uma semente, ou a cura de tudo de uma vez  
**Então:** só o sentido programado falha (o outro ainda chega); uma chamada com a resposta perdida roda no destino e falha para quem chamou como erro de rede; a mesma semente perde as mesmas chamadas e outra semente perde outras; `heal_all` remove toda falha programada  
**Nível:** U  
**Testes:**
  - `src/cluster/transport/memory/tests.rs::a_one_way_cut_stops_one_direction_only_and_heals`
  - `src/cluster/transport/memory/tests.rs::a_lost_reply_runs_the_call_and_fails_the_caller`
  - `src/cluster/transport/memory/tests.rs::the_loss_of_a_link_repeats_from_the_seed`
  - `src/cluster/transport/memory/tests.rs::heal_all_removes_every_programmed_failure`

---

### UC-CHS-004

**Caso:** Uma fila com `maxDeliveries: 2` e a sua dead-letter rodam dentro da rodada de caos, com um consumidor que nunca dá ack nas mensagens veneno (`seq % 3 == 0`)
**Então:** toda mensagem veneno confirmada termina na dead-letter e não é entregue de novo pela sua fila depois disso; uma mensagem confirmada na sua fila nunca chega à dead-letter; o verificador também exige no máximo `maxDeliveries` entregas dessa fila. Um commit de entrega que chega ao dono depois de a própria invisibilidade acabar não devolve à lista de prontas uma mensagem que gastou as entregas: a próxima escolha a esconde por um instante e a próxima liberação a manda para a dead-letter ([D180](30-decisoes.md))  
**Nível:** U, C  
**Testes:**
  - `src/engine/messages/tests/cluster.rs::a_commit_that_arrives_after_its_invisibility_does_not_deliver_past_the_limit`
  - `tests/chaos.rs::a_poison_message_that_reaches_the_dead_letter_after_its_deliveries_is_clean`
  - `tests/chaos.rs::a_poison_message_that_never_reaches_the_dead_letter_is_a_violation`
  - `tests/chaos.rs::a_message_delivered_over_its_limit_is_a_violation`
  - `tests/chaos.rs::a_message_in_both_places_is_a_violation`
  - `tests/chaos.rs::seed_1_keeps_the_guarantees`
  - `tests/chaos.rs::seed_2_keeps_the_guarantees`
  - `tests/chaos.rs::seed_3_keeps_the_guarantees`
  - `tests/chaos.rs::seed_4_keeps_the_guarantees`
  - `tests/chaos.rs::a_range_of_seeds_keeps_the_guarantees`

---

### UC-CHS-005

**Caso:** O coordenador decidiu o commit de um ack, um nó perdeu o register (expirou enquanto o nó estava isolado) e o coordenador o registra de novo antes do commit, quando o recibo da entrega já expirou
**Então:** o register enviado de novo não confere o recibo (o ack vai como `discard`), e o dono aplica o ack que os outros nós já aplicaram; a mensagem não fica só no dono, e o grupo FIFO dela não trava ([D180](30-decisoes.md)). A rodada de caos confere de ponta a ponta (I1: toda mensagem confirmada é entregue)
**Nível:** U, C
**Testes:**
  - `src/cluster/protocol/tests.rs::the_register_repeated_after_the_decision_checks_no_receipt`
  - `tests/chaos.rs::seed_1_keeps_the_guarantees`
  - `tests/chaos.rs::seed_2_keeps_the_guarantees`
  - `tests/chaos.rs::seed_3_keeps_the_guarantees`
  - `tests/chaos.rs::seed_4_keeps_the_guarantees`

---

### UC-CHS-006

**Caso:** O relógio de parede salta para a frente além do `write.pending.ttl` (uma correção do NTP, uma máquina virtual que volta) enquanto um ack está entre o register e o commit, e a mensagem já gastou as entregas
**Então:** o register pendente não expira, porque é medido no relógio monotônico; a ida para a dead-letter que o fim da invisibilidade dispara recebe `409 cluster.conflict` e espera, o ack recebe o commit e é confirmado com `204`, e a mensagem não chega à dead-letter (I5 de [37-garantias.md](37-garantias.md), [D245](30-decisoes.md)). No relógio dos testes um `jump` move só o relógio de parede e um `advance` move os dois
**Nível:** U, C
**Testes:**
  - `src/core/clock/tests.rs::a_jump_moves_the_wall_clock_and_leaves_the_monotonic_one`
  - `src/core/clock/tests.rs::the_manual_monotonic_clock_also_follows_real_time`
  - `src/core/clock/tests.rs::the_system_monotonic_clock_never_goes_back`
  - `tests/replication.rs::a_wall_clock_jump_does_not_expire_an_ack_waiting_for_its_commit`
  - `tests/chaos.rs::seed_1_keeps_the_guarantees`
  - `tests/chaos.rs::a_range_of_seeds_keeps_the_guarantees`

---

### UC-CHS-007

**Caso:** O register de um ack expira de verdade no dono (uma parada maior que o `write.pending.ttl` entre o register e o commit: uma partição longa, um processo parado), e o dono move a mensagem para a dead-letter no intervalo  
**Então:** o commit atrasado do ack registra de novo sem conferir o recibo (a decisão é final, PRB-075), mas o registro é recusado com `message.not-found` porque a mensagem está na dead-letter; o cliente não recebe `204` para uma mensagem que está na dead-letter (I5 de [37-garantias.md](37-garantias.md), PRB-085)  
**Nível:** C  
**Testes:**
  - `tests/replication.rs::an_ack_whose_register_expired_is_not_confirmed_when_the_message_went_to_the_dead_letter`

---

## BNC: Benchmark comparativo local (`bench/run.sh`)

### UC-BNC-001

**Caso:** O `bench/run.sh --dry-run` é executado com um perfil, alguns sistemas e um nível de durabilidade; ou com um sistema, um perfil, um workload ou uma durabilidade que não existe
**Então:** ele imprime o plano (sistemas, workloads, durabilidade, o limite de cada servidor, igual para todos, a parte do executor do OMB, a estimativa de tempo e a ordem dos sistemas em cada rodada, em rodízio) e não sobe nada; o nome desconhecido é recusado com uma mensagem e status diferente de zero. `--cpus` e `--memory` trocam o limite de cada servidor ([38-benchmarks.md](38-benchmarks.md))
**Nível:** U
**Testes:**
  - `bench/run.test.mjs::o dry-run imprime o plano, a estimativa e a ordem em rodízio, sem tocar no Docker`
  - `bench/run.test.mjs::o servidor recebe o mesmo limite para todos os sistemas e o executor fica com o resto`
  - `bench/run.test.mjs::um sistema, um perfil, um workload ou uma durabilidade desconhecidos são recusados`
  - `bench/run.test.mjs::com --nodes 1,3 o plano traz o cluster, e um sistema sem compose-cluster.yml fica só com um nó`

---

### UC-BNC-002

**Caso:** Um sistema entra como uma pasta em `bench/systems/`; os workloads e os perfis são arquivos de `bench/`
**Então:** toda pasta tem um `compose.yml` (um serviço chamado `server`, healthcheck, os limites `BENCH_CPUS` e `BENCH_MEMORY`, imagem fixada), os arquivos `env-` e `driver-` dos dois níveis de durabilidade e um README; o `--systems <nome>` o encontra sem mudar o `run.sh`; cada workload recebe a duração e o aquecimento do perfil, e o perfil `standard` roda os seis
**Nível:** U
**Testes:**
  - `bench/run.test.mjs::cada pasta de bench/systems é um sistema completo, com imagem fixada e os dois níveis de durabilidade`
  - `bench/run.test.mjs::um sistema novo é encontrado pela pasta, sem mudar o run.sh`
  - `bench/run.test.mjs::os seis workloads usam a duração e o aquecimento do perfil`

---

### UC-BNC-003

**Caso:** O `bench/report.mjs` lê a pasta de uma execução (o JSON do OMB de cada rodada, `machine.json`, `failed.txt`)
**Então:** o `results.md` abre com a faixa "local, não representativo", mostra por workload e durabilidade a mediana das rodadas com o mínimo e o máximo (sem intervalo para uma rodada), lista as células que falharam, termina com as diferenças conhecidas de cada sistema e não aponta vencedor; os gráficos de latência e vazão saem em SVG
**Nível:** U
**Testes:**
  - `bench/report.test.mjs::a mediana e os nomes dos arquivos`
  - `bench/report.test.mjs::o relatório abre com a faixa de máquina local`
  - `bench/report.test.mjs::a tabela traz a mediana e o intervalo das rodadas`
  - `bench/report.test.mjs::os gráficos SVG saem e a lista das falhas aparece`
  - `bench/report.test.mjs::o relatório não elege vencedor e anota o RabbitMQ`

---

### UC-BNC-005

**Caso:** O perfil `consume` (ou qualquer workload `backlog-*`) é relatado
**Então:** cada workload `backlog-*` acumula 1 GB com o consumidor parado e o libera (`backlog-1kb`: 1 consumidor; `backlog-100b`: 100 bytes; `backlog-1kb-4c`: 4 partições e 4 consumidores); o relatório mostra a **vazão de drenagem do backlog** (a média do consumo depois do pico do backlog, enquanto ainda resta backlog) no lugar da latência ponta a ponta, que ali é só o tempo na fila, e diz que Taba, RabbitMQ e NATS confirmam cada mensagem enquanto Kafka e Redpanda confirmam um offset em lote; Kafka e Redpanda mantêm `enable.auto.commit=false`. O `bench/cluster-trend.sh` com `MODE=consume` mede a mesma drenagem só do Taba, com um nó e com três
**Nível:** U
**Testes:**
  - `bench/report.test.mjs::a drenagem do backlog é a média do consumo desde o pico, sem o consumidor parado`
  - `bench/report.test.mjs::o workload de backlog mostra a drenagem no lugar da latência e avisa que a confirmação não é igual`
  - `bench/run.test.mjs::o perfil consume roda só os workloads de backlog e todos os sistemas leem o backlog com confirmação manual`

---

### UC-BNC-006

**Caso:** O custo de uma mensagem é medido dentro do processo de teste, sem contêiner: o heap por mensagem esperando, as chamadas ao heap e o tempo de publicar, tomar e confirmar
**Então:** um binário de teste com um alocador contador por cima do mimalloc publica 5 000 mensagens de 1 KB pela API HTTP de um nó real e imprime o heap vivo por mensagem (pedido e reservado, por tamanho de bloco), o que sobra depois do ack e as chamadas ao heap por mensagem do nó (as do cliente ficam de fora); mais dois testes imprimem as requisições por segundo de publicar, tomar e confirmar com 16 clientes; o teste do motor imprime o tempo por mensagem de cada operação e confere que a fila termina vazia; uma mensagem está "na memória" até ser confirmada ou ir para o disco
**Nível:** I e U
**Testes:**
  - `tests/memory_cost.rs::heap_cost_of_a_message`
  - `tests/memory_cost.rs::throughput_of_publish_take_and_ack`
  - `tests/memory_cost.rs::throughput_of_take_and_of_ack_apart`
  - `tests/memory_cost.rs::throughput_by_concurrency`
  - `tests/memory_cost.rs::throughput_in_batches`
  - `tests/memory_cost.rs::cost_of_the_cluster_path`
  - `src/engine/messages/tests/cost.rs::publishing_taking_and_acking_a_deep_backlog_one_by_one`
  - `src/engine/messages/tests/cost.rs::a_message_is_in_memory_until_it_is_acked_or_demoted`

---

### UC-BNC-007

**Caso:** Um sistema não consegue completar o `max-rate-1kb` (o NATS JetStream com `sync_interval: always` faz um fsync por mensagem; as publicações passam do tempo do cliente e o controlador de taxa do OMB derruba a taxa a zero), e a pasta dele tem um arquivo `max-rate-sweep` com taxas fixas
**Então:** o `bench/run.sh` troca o `max-rate-1kb` desse sistema por uma célula `rate-<n>-1kb` por taxa (o `simple-1kb` com essa taxa), o plano diz isso, e os outros sistemas seguem com a taxa máxima; o `generate-bench.mjs` mostra para esse sistema a maior taxa que ele sustentou (consumiu pelo menos 95 % dela) e diz isso na nota do gráfico; um sistema que não sustentou nenhuma fica fora das barras, e uma segunda linha da nota diz até onde ele chegou (a maior taxa de 10 s) e por quê ([38-benchmarks.md](38-benchmarks.md#resultados))
**Nível:** U
**Testes:**
  - `bench/run.test.mjs::um sistema com max-rate-sweep troca a taxa máxima por taxas fixas e os outros seguem com a taxa máxima`

---

### UC-BNC-008

**Caso:** O benchmark roda em outra máquina: `bench/run.sh --target ssh --host usuario@ip` (ou `BENCH_HOST` em `bench/remote.env`), um host Linux com Docker acessado por chave SSH
**Então:** o `bench/remote.sh` copia para o host só o que a rodada precisa, com fim de linha LF, e inicia ali o `bench/run.sh` numa sessão própria; o log é acompanhado e `Ctrl+C` só para de acompanhar; no fim, a pasta da rodada, o log e o código de saída voltam para `bench/results/`; o `status` diz qual rodada está em andamento ou como terminou; host ausente, opção remota sem `--target ssh`, destino desconhecido e rodada que o host não tem são recusados ([38-benchmarks.md](38-benchmarks.md#em-outra-máquina-por-ssh))
**Nível:** U
**Testes:**
  - `bench/remote.test.mjs::--target ssh copies the code to the host with LF line endings and runs the plan there`
  - `bench/remote.test.mjs::a remote run is started in the background, followed, and its log and exit code come back`
  - `bench/remote.test.mjs::the remote run refuses a missing host, a remote flag without --target ssh and a missing run`

---

## GTW: Gateway para os SDKs da AWS

### UC-GTW-001

**Caso:** O arquivo de credenciais do gateway liga cada chave de acesso a um segredo e a um token do Taba; é lido de novo com o nó no ar, um conteúdo novo inválido mantém as chaves anteriores, e um arquivo que não pode ser lido na partida impede o nó de subir ([39-gateway.md](39-gateway.md))  
**Nível:** U  
**Testes:**
  - `src/gateway/aws/credentials/tests.rs::a_valid_file_gives_the_secret_and_the_token_of_each_key`
  - `src/gateway/aws/credentials/tests.rs::an_entry_without_a_secret_or_a_token_is_refused`
  - `src/gateway/aws/credentials/tests.rs::the_file_is_read_again_and_an_invalid_one_keeps_the_previous_keys`
  - `src/gateway/aws/credentials/tests.rs::an_unreadable_file_at_the_start_is_an_error`
  - `src/gateway/tests.rs::the_credentials_file_is_optional_but_an_invalid_one_stops_the_start`

---

### UC-GTW-002

**Caso:** Um pedido assinado com SigV4 é aceito quando a assinatura, a data (15 minutos para cada lado) e o corpo conferem (inclusive o vetor da suíte de testes da AWS); segredo errado, caminho ou corpo alterado, hash de corpo declarado que não é o do corpo, ou data antiga são recusados  
**Nível:** U  
**Testes:**
  - `src/gateway/aws/sigv4/tests.rs::hmac_matches_the_rfc_4231_vector`
  - `src/gateway/aws/sigv4/tests.rs::the_signature_of_the_aws_test_suite_is_accepted`
  - `src/gateway/aws/sigv4/tests.rs::a_wrong_secret_or_a_changed_request_does_not_match`
  - `src/gateway/aws/sigv4/tests.rs::a_signature_far_from_the_clock_is_expired`
  - `src/gateway/aws/sigv4/tests.rs::what_sign_produces_verify_accepts_with_a_body_and_a_query`
  - `src/gateway/aws/sigv4/tests.rs::a_declared_payload_hash_that_is_not_the_body_is_refused`
  - `src/gateway/aws/sigv4/tests.rs::a_missing_or_malformed_authorization_header_is_reported`
  - `src/gateway/aws/sigv4/tests.rs::the_amz_date_is_read_in_utc`

---

### UC-GTW-003

**Caso:** Um erro da API do cliente vira o erro da AWS que o SDK espera: tópico que não existe é `QueueDoesNotExist`, erro de permissão `AccessDenied`, sobrecarga `ThrottlingException` / `RequestThrottled` e erro de cluster ou drain `ServiceUnavailable` (falha do lado do servidor, com `Retry-After`)  
**Nível:** U  
**Testes:**
  - `src/gateway/aws/errors/tests.rs::a_topic_that_does_not_exist_is_a_queue_that_does_not_exist`
  - `src/gateway/aws/errors/tests.rs::permission_errors_are_access_denied`
  - `src/gateway/aws/errors/tests.rs::overload_and_cluster_errors_tell_the_client_to_retry`
  - `src/gateway/aws/errors/tests.rs::a_validation_error_is_an_invalid_parameter_and_an_unknown_one_is_internal`

---

### UC-GTW-004

**Caso:** O XML do protocolo Query escapa os caracteres reservados, descarta os que o XML 1.0 não comporta e mantém o texto acentuado  
**Nível:** U  
**Testes:**
  - `src/gateway/aws/xml/tests.rs::the_reserved_characters_are_escaped`
  - `src/gateway/aws/xml/tests.rs::control_characters_xml_cannot_carry_are_dropped_and_text_is_kept`
  - `src/gateway/aws/xml/tests.rs::elements_are_written_in_order`

---

### UC-GTW-005

**Caso:** O formulário do protocolo Query é decodificado no formato do protocolo JSON (listas numeradas em ordem, listas de objetos), e nome repetido ou em conflito, pares demais, posição grande demais, caminho fundo demais ou texto que não é UTF-8 são recusados  
**Nível:** U  
**Testes:**
  - `src/gateway/aws/form/tests.rs::plain_pairs_are_decoded_with_plus_as_space`
  - `src/gateway/aws/form/tests.rs::numbered_segments_become_lists_in_numeric_order`
  - `src/gateway/aws/form/tests.rs::lists_of_objects_keep_their_fields`
  - `src/gateway/aws/form/tests.rs::a_repeated_or_conflicting_name_is_refused`
  - `src/gateway/aws/form/tests.rs::limits_bound_what_a_form_can_ask_for`
  - `src/gateway/aws/form/tests.rs::text_that_is_not_utf8_is_refused`

---

### UC-GTW-006

**Caso:** O gateway chama a API do cliente em processo com o token da chave de acesso, o endereço da conexão do chamador e os cabeçalhos de IP do proxy, nunca repassa a assinatura da AWS, e transforma um erro da API no erro da AWS com o `Retry-After`  
**Nível:** U  
**Testes:**
  - `src/gateway/backend/tests.rs::the_call_carries_the_token_the_peer_and_the_proxy_headers`
  - `src/gateway/backend/tests.rs::the_aws_signature_never_reaches_the_client_api`
  - `src/gateway/backend/tests.rs::a_body_goes_with_its_content_type`
  - `src/gateway/backend/tests.rs::an_error_of_the_api_becomes_an_aws_error_with_the_retry_after`

---

### UC-GTW-007

**Caso:** Uma mensagem sem atributos é guardada como o texto puro; com atributos é guardada num envelope que volta inteiro; `MD5OfMessageBody` e `MD5OfMessageAttributes` seguem a codificação da AWS; os atributos de um pedido são conferidos (tipo, valor, nome, até 10)  
**Nível:** U  
**Testes:**
  - `src/gateway/envelope/tests.rs::a_message_without_attributes_is_stored_as_its_plain_text`
  - `src/gateway/envelope/tests.rs::a_message_with_attributes_is_an_envelope_that_comes_back_whole`
  - `src/gateway/envelope/tests.rs::a_message_that_was_not_published_through_the_gateway_is_read_as_text`
  - `src/gateway/envelope/tests.rs::the_md5_of_the_body_is_the_md5_of_its_bytes`
  - `src/gateway/envelope/tests.rs::the_md5_of_the_attributes_follows_the_aws_encoding`
  - `src/gateway/envelope/tests.rs::the_names_are_sorted_before_the_md5`
  - `src/gateway/envelope/tests.rs::the_attributes_of_a_request_are_checked`

---

### UC-GTW-008

**Caso:** O nome de uma fila padrão do SQS é o nome do tópico do Taba, a URL e o ARN o carregam e voltam, e nomes que o SQS recusa e nomes `-dead-letter` são recusados; um nome `.fifo` é o tópico FIFO do nome sem o sufixo  
**Nível:** U  
**Testes:**
  - `src/gateway/naming/tests.rs::a_valid_sqs_name_is_the_topic_name`
  - `src/gateway/naming/tests.rs::names_sqs_refuses_are_refused`
  - `src/gateway/naming/tests.rs::the_dead_letter_names_are_refused_and_a_fifo_name_is_the_topic_without_the_suffix`
  - `src/gateway/naming/tests.rs::the_url_and_the_arn_carry_the_name_and_come_back`
  - `src/gateway/naming/tests.rs::a_url_without_an_account_and_a_name_is_a_queue_that_does_not_exist`

---

### UC-GTW-009

**Caso:** O `ReceiptHandle` carrega o `id` da mensagem e o `receiptToken` (seguro em URL, sem estado), e um texto que não é um handle é `ReceiptHandleIsInvalid`  
**Nível:** U  
**Testes:**
  - `src/gateway/sqs/receipt/tests.rs::a_handle_gives_back_the_id_and_the_receipt_token`
  - `src/gateway/sqs/receipt/tests.rs::a_handle_is_safe_in_a_url_and_in_a_form`
  - `src/gateway/sqs/receipt/tests.rs::a_text_that_is_not_a_handle_is_invalid`

---

### UC-GTW-010

**Caso:** O protocolo JSON é escolhido pelo `X-Amz-Target`, nomeia a ação, decodifica um corpo objeto e escreve o erro com `__type` e o cabeçalho `x-amzn-query-error`  
**Nível:** U  
**Testes:**
  - `src/gateway/sqs/protocol_json/tests.rs::the_target_header_chooses_the_protocol_and_names_the_action`
  - `src/gateway/sqs/protocol_json/tests.rs::a_target_that_is_not_sqs_is_an_invalid_action`
  - `src/gateway/sqs/protocol_json/tests.rs::the_body_is_an_object_and_an_empty_body_is_no_parameters`
  - `src/gateway/sqs/protocol_json/tests.rs::an_error_carries_both_names_of_the_code`
  - `src/gateway/sqs/protocol_json/tests.rs::a_result_without_content_is_an_empty_object`

---

### UC-GTW-011

**Caso:** O protocolo Query lê a ação e os parâmetros do corpo e da query, dá às listas o formato do protocolo JSON (atributos, tags, nomes, entradas de lote) e escreve resultados e erros como o XML do protocolo (listas planas, pares `Name`/`Value`)  
**Nível:** U  
**Testes:**
  - `src/gateway/sqs/protocol_query/tests.rs::the_action_and_the_parameters_come_from_the_body_and_the_query`
  - `src/gateway/sqs/protocol_query/tests.rs::a_request_without_an_action_is_refused`
  - `src/gateway/sqs/protocol_query/tests.rs::the_query_lists_take_the_shape_of_the_json_protocol`
  - `src/gateway/sqs/protocol_query/tests.rs::batch_entries_and_their_message_attributes_take_the_shape_of_the_json_protocol`
  - `src/gateway/sqs/protocol_query/tests.rs::a_result_is_written_as_the_xml_of_the_protocol`
  - `src/gateway/sqs/protocol_query/tests.rs::lists_are_flat_repeated_elements_and_the_batch_entries_are_named_by_the_action`
  - `src/gateway/sqs/protocol_query/tests.rs::an_action_without_data_answers_only_the_metadata`
  - `src/gateway/sqs/protocol_query/tests.rs::an_error_is_written_with_its_query_code`
  - `src/gateway/sqs/protocol_query/tests.rs::the_lists_may_be_named_in_the_plural_as_the_java_sdks_do`

---

### UC-GTW-012

**Caso:** As chaves do gateway vêm desligadas, têm as portas documentadas, são lidas do ambiente, e uma porta do gateway que repete outra do nó ou uma URL pública sem esquema são recusadas  
**Nível:** U  
**Testes:**
  - `src/gateway/tests.rs::the_gateway_is_off_by_default_and_has_the_documented_ports`
  - `src/gateway/tests.rs::the_keys_of_the_gateway_are_read_from_the_environment`
  - `src/gateway/tests.rs::the_port_of_the_gateway_cannot_repeat_another_port_of_the_node`
  - `src/gateway/tests.rs::a_public_url_without_a_scheme_is_refused`

---

### UC-GTW-013

**Caso:** A porta do SQS atende os dois protocolos contra uma API do cliente falsa: um envio publica texto puro (ou o envelope, com atributos) com o atraso e a fila vinda do caminho, um recebimento dá o handle, a contagem e a hora do envio, e erros e ações desconhecidas são respondidos no protocolo do client  
**Nível:** U  
**Testes:**
  - `src/gateway/sqs/tests.rs::a_send_over_the_json_protocol_publishes_plain_text_and_answers_the_md5`
  - `src/gateway/sqs/tests.rs::a_send_over_the_query_protocol_answers_xml`
  - `src/gateway/sqs/tests.rs::a_message_with_attributes_is_published_as_the_envelope`
  - `src/gateway/sqs/tests.rs::a_receive_gives_the_handle_the_count_and_the_sent_time`
  - `src/gateway/sqs/tests.rs::an_error_of_the_queue_is_answered_in_the_protocol_of_the_client`
  - `src/gateway/sqs/tests.rs::an_unknown_action_is_refused`
  - `src/gateway/sqs/tests.rs::the_parameters_are_read_as_numbers_or_texts`

---

### UC-GTW-014

**Caso:** Com a autenticação do Taba ligada, uma chamada assinada roda com o token da sua chave; segredo errado, chave desconhecida, falta de assinatura ou corpo alterado depois de assinado são recusados e nada chega à API do cliente  
**Nível:** U  
**Testes:**
  - `src/gateway/sqs/tests.rs::with_authentication_on_a_signed_call_runs_with_the_token_of_the_key`
  - `src/gateway/sqs/tests.rs::with_authentication_on_a_wrong_secret_an_unknown_key_or_no_signature_is_refused`
  - `src/gateway/sqs/tests.rs::a_body_changed_after_signing_is_refused`

---

### UC-GTW-015

**Caso:** Os atributos de uma fila viram campos da fila do Taba ou tags do gateway, são conferidos (faixa, nome, `RedrivePolicy`), a `Policy` da fila é aceita e ignorada, os padrões do SQS valem para o que a fila não define, as tags precisam caber numa tag do Taba, e o token da listagem volta a onde a página parou  
**Nível:** U  
**Testes:**
  - `src/gateway/sqs/queues/tests.rs::the_attributes_that_have_a_field_in_taba_use_it_and_the_others_go_to_tags`
  - `src/gateway/sqs/queues/tests.rs::values_out_of_range_and_unknown_names_are_refused`
  - `src/gateway/sqs/queues/tests.rs::the_queue_policy_that_sns_needs_is_accepted_and_has_no_effect`
  - `src/gateway/sqs/queues/tests.rs::a_queue_says_its_defaults_and_the_gateway_tags_stay_hidden`
  - `src/gateway/sqs/queues/tests.rs::a_queue_without_settings_has_the_defaults_of_sqs`
  - `src/gateway/sqs/queues/tests.rs::tags_the_application_chooses_must_fit_a_taba_tag`
  - `src/gateway/sqs/queues/tests.rs::the_queue_comes_from_the_url`
  - `src/gateway/sqs/queues/tests.rs::the_list_token_comes_back_to_where_the_page_stopped`

---

### UC-GTW-016

**Caso:** As ações de mensagem conferem o que o SQS confere: caracteres permitidos, tamanho, atraso (o da fila vale se a mensagem não diz), lotes de 1 a 10 entradas com ids válidos e distintos, atributos pedidos por nome, `All` ou prefixo; os itens da resposta de um lote viram sucessos ou erros da AWS, e apagar o que já não existe não é erro  
**Nível:** U  
**Testes:**
  - `src/gateway/sqs/messages/tests.rs::only_the_characters_sqs_allows_are_accepted_in_a_body`
  - `src/gateway/sqs/messages/tests.rs::a_message_is_prepared_with_its_delay_md5_and_size_limit`
  - `src/gateway/sqs/messages/tests.rs::a_batch_has_one_to_ten_entries_with_distinct_valid_ids`
  - `src/gateway/sqs/messages/tests.rs::the_attributes_a_receive_asks_for_are_matched_by_name_all_or_prefix`
  - `src/gateway/sqs/messages/tests.rs::the_items_of_a_batch_answer_become_successes_or_aws_errors`
  - `src/gateway/sqs/messages/tests.rs::deleting_what_is_already_gone_is_not_an_error`
  - `src/gateway/sqs/messages/tests.rs::a_failed_entry_says_who_is_to_blame_and_the_code`

---

### UC-GTW-017

**Caso:** Num nó real, a porta do SQS só abre com a chave ligada; os protocolos JSON e Query compartilham as mesmas filas e um client nativo do Taba lê o que o SQS enviou e o contrário; uma mensagem com atributos é um envelope para o consumidor nativo e sem eles texto puro; os atributos e as contagens de uma fila acompanham as mensagens  
**Nível:** I  
**Testes:**
  - `tests/gateway_sqs.rs::with_the_key_off_the_gateway_does_not_open_a_port`
  - `tests/gateway_sqs.rs::without_authentication_both_protocols_share_the_queues_and_a_native_client_reads_them`
  - `tests/gateway_sqs.rs::a_message_with_attributes_is_an_envelope_for_a_native_consumer_and_plain_text_without_them`
  - `tests/gateway_sqs.rs::the_attributes_of_a_queue_come_back_and_the_counts_follow_the_messages`

---

### UC-GTW-018

**Caso:** Num nó real com autenticação, a chave de acesso decide o que o gateway pode: valem as permissões e os prefixos do token, segredo errado, chave desconhecida e falta de assinatura são recusados com os códigos da AWS, e o `ListQueues` mostra só o que o token alcança  
**Nível:** I  
**Testes:**
  - `tests/gateway_sqs.rs::with_authentication_the_key_decides_what_the_gateway_may_do`

---

### UC-GTW-019

**Caso:** Um nó em drain, sem outro nó, responde a chamada do SQS com `ServiceUnavailable`, falha do lado do servidor com `Retry-After`, e o SDK tenta de novo  
**Nível:** I  
**Testes:**
  - `tests/gateway_sqs.rs::a_draining_node_tells_the_sdk_to_try_again`

---

### UC-GTW-020

**Caso:** Um id de grupo ou de deduplicação que o Taba não aceita (o SQS permite mais pontuação) vai como um hash estável e o original viaja no envelope, mesmo sem atributos, e volta no recebimento; um id que o Taba aceita vai como está  
**Nível:** U  
**Testes:**
  - `src/gateway/envelope/tests.rs::the_original_ids_of_a_fifo_message_travel_in_an_envelope_even_without_attributes`
  - `src/gateway/envelope/tests.rs::the_sha256_is_hexadecimal`
  - `src/gateway/naming/tests.rs::a_group_id_taba_accepts_goes_as_it_is_and_another_becomes_a_hash_that_keeps_the_original`
  - `src/gateway/naming/tests.rs::an_sqs_id_has_up_to_128_letters_digits_and_punctuation`
  - `src/gateway/sqs/messages/tests.rs::ids_taba_does_not_accept_go_as_hashes_and_the_original_travels_in_the_envelope`
  - `tests/gateway_sqs.rs::a_group_id_with_punctuation_taba_does_not_accept_comes_back_as_it_was_sent`

---

### UC-GTW-021

**Caso:** Os atributos de uma fila FIFO (`FifoQueue`, `ContentBasedDeduplication`, `DeduplicationScope`, `FifoThroughputLimit`) são lidos e conferidos, o nome e o `FifoQueue` precisam concordar, `ContentBasedDeduplication` só existe em fila FIFO, e uma fila FIFO não pode ter atraso  
**Nível:** U  
**Testes:**
  - `src/gateway/sqs/queues/tests.rs::the_fifo_attributes_are_read_and_the_content_based_deduplication_is_a_tag`
  - `src/gateway/sqs/queues/tests.rs::the_name_and_the_attributes_must_agree_on_the_kind_of_queue`
  - `src/gateway/sqs/queues/tests.rs::a_fifo_queue_cannot_have_a_delay`

---

### UC-GTW-022

**Caso:** Um envio para fila FIFO exige `MessageGroupId` e um id de deduplicação (ou a deduplicação por conteúdo, em que o id é o SHA-256 do corpo), recusa atraso maior que 0 (aceita `DelaySeconds=0`, como a AWS), e responde um `SequenceNumber` que cresce com o id da mensagem  
**Nível:** U  
**Testes:**
  - `src/gateway/sqs/messages/tests.rs::a_fifo_message_needs_a_group_and_a_deduplication_id`
  - `src/gateway/sqs/messages/tests.rs::with_content_based_deduplication_the_id_is_the_hash_of_the_body`
  - `src/gateway/sqs/messages/tests.rs::a_fifo_message_has_no_delay`
  - `src/gateway/sqs/messages/tests.rs::the_sequence_number_grows_with_the_message_id_inside_a_group`

---

### UC-GTW-023

**Caso:** A `RedrivePolicy` nomeia a fila de dead-letter (a contagem e o ARN são lidos e conferidos) e uma fila conhece a fila de dead-letter que nomeou e a origem da qual é a dead-letter  
**Nível:** U  
**Testes:**
  - `src/gateway/sqs/queues/tests.rs::the_redrive_policy_names_the_dead_letter_queue_and_the_count`
  - `src/gateway/sqs/queues/tests.rs::a_queue_knows_its_dead_letter_queue_and_the_source_it_is_the_dead_letter_of`
  - `tests/gateway_sqs.rs::the_queue_named_as_the_dead_letter_queue_shows_what_the_source_dead_letters`

---

### UC-GTW-024

**Caso:** Num nó real, uma fila FIFO é o tópico FIFO do Taba sem o sufixo (uma fila padrão de mesmo nome não existe ao lado), um grupo é entregue em ordem e uma mensagem por vez, um id de deduplicação repetido é uma mensagem, o envio confere o grupo, o id e o atraso (`DelaySeconds=0` passa, no envio avulso, no lote e nos dois protocolos), e a fila nomeada como dead-letter mostra o que a origem manda para a dead-letter e é liberada quando a origem é apagada  
**Nível:** I  
**Testes:**
  - `tests/gateway_sqs.rs::a_fifo_queue_is_the_fifo_topic_of_the_name_without_the_suffix`
  - `tests/gateway_sqs.rs::a_fifo_send_checks_the_group_the_deduplication_and_the_delay_as_sqs_does`

---

### UC-GTW-025

**Caso:** A assinatura de uma chamada a uma porta da AWS é conferida para o serviço dessa porta (`sqs` ou `sns`, o mesmo arquivo de credenciais): uma chamada assinada para o outro serviço, com segredo errado, chave desconhecida ou sem assinatura é recusada, o token da chave vale, e com a autenticação desligada ninguém é conferido; os parâmetros e a resposta HTTP são lidos e escritos do mesmo jeito para os dois serviços  
**Nível:** U  
**Testes:**
  - `src/gateway/aws/auth/tests.rs::a_call_signed_for_the_service_of_the_port_gets_the_token_of_its_key`
  - `src/gateway/aws/auth/tests.rs::a_call_signed_for_another_service_is_refused`
  - `src/gateway/aws/auth/tests.rs::a_wrong_secret_an_unknown_key_and_a_missing_signature_are_refused`
  - `src/gateway/aws/auth/tests.rs::with_the_authentication_off_nobody_is_checked_and_the_region_is_the_signed_one_or_the_default`
  - `src/gateway/aws/reply/tests.rs::the_answer_carries_the_status_the_content_type_the_request_id_and_the_extra_headers`
  - `src/gateway/aws/params/tests.rs::a_number_comes_as_a_json_number_or_as_text_and_an_empty_text_is_absent`
  - `src/gateway/aws/params/tests.rs::texts_lists_and_maps_are_read_from_the_shape_both_protocols_give`
  - `src/gateway/aws/params/tests.rs::a_path_segment_is_escaped_for_the_client_api`
  - `src/gateway/sns/tests.rs::with_authentication_the_call_is_signed_for_sns_and_carries_the_token_of_the_key`

---

### UC-GTW-026

**Caso:** Um tópico do SNS é um distribuidor do Taba de mesmo nome: o formulário Query e o XML (members e entries), os ARNs, o `CreateTopic` (idempotente, tags, recusa de nome de fila, de nome FIFO ou reservado e dos atributos que o distribuidor não cumpre), o `ListTopics` (só distribuidores, paginado), os atributos, o `DeleteTopic` (idempotente, nunca apaga uma fila) e as tags; os códigos de erro do SNS  
**Nível:** U  
**Testes:**
  - `src/gateway/sns/protocol/tests.rs::the_member_and_entry_levels_of_the_form_disappear`
  - `src/gateway/sns/protocol/tests.rs::a_list_of_texts_and_the_query_string_of_a_get_are_read`
  - `src/gateway/sns/protocol/tests.rs::a_request_without_an_action_or_with_a_broken_form_is_refused`
  - `src/gateway/sns/protocol/tests.rs::a_result_is_written_with_members_and_entries`
  - `src/gateway/sns/protocol/tests.rs::an_action_without_data_answers_only_the_metadata_and_text_is_escaped`
  - `src/gateway/sns/protocol/tests.rs::an_error_names_the_sns_code_and_who_is_to_blame`
  - `src/gateway/sns/tests.rs::an_unknown_action_is_invalid_and_an_unsupported_one_says_so`
  - `src/gateway/sns/tests.rs::an_answer_is_xml_with_the_request_id_in_the_body_and_in_the_header`
  - `src/gateway/sns/tests.rs::a_body_over_the_limit_is_refused`
  - `src/gateway/sns/topics/tests.rs::a_topic_is_a_distributor_with_the_same_name_and_creating_it_again_answers_the_same_arn`
  - `src/gateway/sns/topics/tests.rs::a_name_that_is_a_queue_a_fifo_topic_or_a_bad_name_is_refused`
  - `src/gateway/sns/topics/tests.rs::the_display_name_and_the_policy_are_accepted`
  - `src/gateway/sns/topics/tests.rs::the_list_has_only_the_topics_and_goes_on_with_the_token_through_pages_full_of_queues`
  - `src/gateway/sns/topics/tests.rs::the_attributes_of_a_topic_count_its_subscriptions`
  - `src/gateway/sns/topics/tests.rs::deleting_a_topic_removes_it_and_deleting_what_is_not_a_topic_changes_nothing`
  - `src/gateway/sns/topics/tests.rs::the_tags_of_a_topic_are_added_replaced_removed_and_listed`
  - `src/gateway/naming/tests.rs::a_topic_name_is_a_distributor_name_and_the_fifo_and_dead_letter_names_are_refused`
  - `src/gateway/naming/tests.rs::the_topic_arn_and_the_subscription_arn_carry_their_names_and_come_back`
  - `src/gateway/aws/errors/tests.rs::for_sns_a_topic_that_does_not_exist_is_not_found_and_a_refused_request_is_an_invalid_parameter`
  - `src/gateway/aws/errors/tests.rs::for_sns_permission_throttling_and_cluster_errors_keep_their_meaning`

---

### UC-GTW-027

**Caso:** A assinatura de uma fila é um alvo exato (`match: all`) do distribuidor (um prefixo enquanto o cluster está em upgrade, e os prefixos de versões anteriores continuam valendo, são listados e removidos): `Subscribe` (idempotente, a fila precisa existir e ser do tipo que o ARN diz, FIFO pelo nome `.fifo`, no máximo 20), `Unsubscribe` (idempotente), as listas, os atributos de uma assinatura (nunca crua, nunca pendente); o que o distribuidor não faz (entrega crua, política de filtro, outros protocolos, outros atributos) é recusado com uma mensagem que o nomeia e não muda nada  
**Nível:** U  
**Testes:**
  - `src/gateway/sns/subscriptions/tests.rs::subscribing_a_queue_adds_it_as_an_exact_target_and_the_arn_says_topic_and_queue`
  - `src/gateway/sns/subscriptions/tests.rs::a_fifo_queue_is_subscribed_by_its_topic_name_and_listed_with_its_fifo_name`
  - `src/gateway/sns/subscriptions/tests.rs::what_the_distributor_cannot_do_is_refused_with_a_clear_message`
  - `src/gateway/sns/subscriptions/tests.rs::a_topic_that_does_not_exist_or_a_dead_letter_queue_cannot_be_subscribed`
  - `src/gateway/sns/subscriptions/tests.rs::the_twenty_first_subscription_is_refused_and_the_first_twenty_stay`
  - `src/gateway/sns/subscriptions/tests.rs::unsubscribing_removes_the_target_and_doing_it_twice_is_not_an_error`
  - `src/gateway/sns/subscriptions/tests.rs::the_subscriptions_of_a_topic_and_of_all_the_topics_are_listed`
  - `src/gateway/sns/subscriptions/tests.rs::the_attributes_of_a_subscription_say_it_is_confirmed_and_never_raw`
  - `src/gateway/sns/subscriptions/tests.rs::while_the_cluster_is_upgraded_a_subscription_is_a_prefix_and_both_kinds_are_listed_and_removed`

---

### UC-GTW-028

**Caso:** Uma publicação é uma notificação (envelope do SNS sem assinatura, `Subject`, `MessageAttributes`, `MessageStructure=json`) publicada uma vez no distribuidor com o `MessageId` que quem publica recebe; o que um tópico deste gateway não comporta é recusado antes de publicar qualquer coisa; um tópico que não existe ou um nome de fila é `NotFound`; uma cópia que falha faz a chamada falhar; um lote publica cada entrada, falha uma entrada sozinha e falha inteiro quando o formato é errado  
**Nível:** U  
**Testes:**
  - `src/gateway/sns/protocol/tests.rs::the_message_attributes_and_the_batch_entries_have_the_shape_the_actions_read`
  - `src/gateway/sns/publish/tests.rs::a_publication_is_one_notification_to_the_distributor_with_the_id_the_application_gets`
  - `src/gateway/sns/publish/tests.rs::the_subject_and_the_message_attributes_go_inside_the_notification`
  - `src/gateway/sns/publish/tests.rs::text_that_needs_escaping_survives_the_notification`
  - `src/gateway/sns/publish/tests.rs::a_message_for_each_protocol_gives_the_queue_the_sqs_text_or_the_default`
  - `src/gateway/sns/publish/tests.rs::what_a_topic_of_this_gateway_cannot_take_is_refused_before_anything_is_published`
  - `src/gateway/sns/publish/tests.rs::publishing_to_a_topic_that_does_not_exist_or_to_a_queue_is_not_found_and_publishes_nothing`
  - `src/gateway/sns/publish/tests.rs::a_topic_with_no_subscription_accepts_the_publication`
  - `src/gateway/sns/publish/tests.rs::when_a_copy_fails_the_call_fails_so_the_application_publishes_again`
  - `src/gateway/sns/publish/tests.rs::a_batch_publishes_each_entry_and_answers_an_id_for_each`
  - `src/gateway/sns/publish/tests.rs::an_entry_that_is_wrong_fails_alone_and_the_others_go`
  - `src/gateway/sns/publish/tests.rs::a_batch_with_a_bad_shape_or_a_missing_topic_fails_as_a_whole`
  - `src/gateway/sns/publish/tests.rs::the_notification_has_the_fields_of_sns_and_none_of_the_signature`

---

### UC-GTW-029

**Caso:** O gateway SNS vem desligado e liga sozinho (independente do SQS); num nó real uma publicação chega às filas assinadas e só a elas, na notificação com o id que quem publica recebeu, a API nativa enxerga o distribuidor e os alvos dele (e um prefixo posto pela API nativa é uma assinatura), uma fila cujo nome só começa igual ao da assinada não recebe nada, assinaturas feitas no mesmo instante ficam todas, tópicos e filas ficam separados, valem as permissões e os prefixos do token e o serviço da assinatura, e um nó em drain diz ao SDK para tentar de novo  
**Nível:** I  
**Testes:**
  - `src/gateway/tests.rs::the_sns_gateway_is_off_by_default_and_its_keys_are_read_from_the_environment`
  - `tests/gateway_sns.rs::a_publication_reaches_the_queues_subscribed_and_only_those_and_the_native_api_sees_the_same`
  - `tests/gateway_sns.rs::a_publication_from_the_native_api_and_one_from_sns_are_the_same_to_the_queue`
  - `tests/gateway_sns.rs::a_subscription_reaches_only_its_queue_and_subscriptions_at_the_same_time_are_all_kept`
  - `tests/gateway_sns.rs::with_authentication_the_key_and_the_service_of_the_signature_decide_what_sns_may_do`
  - `tests/gateway_sns.rs::a_draining_node_tells_the_sdk_to_try_again`

---

### UC-GTW-030

**Case:** SQS and SNS are served on one port: the port of the gateway cannot repeat another port of the node for either protocol and opens when SQS or SNS is on; a request goes to the protocol of the service in the credential scope of its signature, of the SQS JSON `X-Amz-Target`, or, unsigned, of the `Action` of its form, with the body kept; a call for a protocol that is off answers `404` with the key that turns it on
**Nível:** I
**Testes:**
  - `src/gateway/tests.rs::the_one_port_of_the_gateway_cannot_repeat_another_port_of_the_node_for_either_protocol`
  - `src/gateway/dispatch/tests.rs::a_signed_call_goes_to_the_service_of_its_credential_scope`
  - `src/gateway/dispatch/tests.rs::the_json_protocol_of_sqs_is_known_by_its_target_header`
  - `src/gateway/dispatch/tests.rs::an_unsigned_form_goes_to_the_service_of_its_action_and_its_body_is_kept`
  - `src/gateway/dispatch/tests.rs::an_unsigned_call_for_a_service_that_is_off_is_told_so`
  - `src/gateway/dispatch/tests.rs::a_service_that_is_off_answers_with_the_key_that_turns_it_on`
  - `src/gateway/dispatch/tests.rs::a_body_over_the_limit_is_left_to_the_sqs_handler`
  - `src/gateway/dispatch/tests.rs::every_action_of_sns_the_port_knows_is_a_distinct_name`
  - `tests/gateway_sns.rs::one_port_serves_both_protocols_and_a_protocol_that_is_off_says_which_key_turns_it_on`

---

## IAC: Providers Terraform, OpenTofu e Pulumi

### UC-IAC-001

**Caso:** A configuração do provider vem dos atributos ou, quando omitidos, de `TABA_URL`, `TABA_TOKEN`, `TABA_CA_CERT` e `TABA_CREATE_OR_UPDATE` ([40-terraform.md](40-terraform.md))  
**Então:** Os padrões são aplicados (`request_timeout` 30s, `retry_max_wait` 3m; `0s` desliga as novas tentativas); endpoint ausente, duração ou certificado inválido, ou espera negativa são erro de configuração; a CA privada vem do PEM, do arquivo ou do ambiente  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/provider_test.go::TestTheSchemasAreValid`
  - `connectors/terraform/internal/provider/provider_test.go::TestTheConfigurationFallsBackToTheEnvironmentAndAppliesTheDefaults`
  - `connectors/terraform/internal/provider/provider_test.go::TestAnInvalidConfigurationIsRefused`
  - `connectors/terraform/internal/provider/provider_test.go::TestTheCertificateAuthorityComesFromThePEMTheFileOrTheEnvironment`

---

### UC-IAC-002

**Caso:** `taba_queue` cria uma fila só com o que foi declarado ([40-terraform.md](40-terraform.md))  
**Então:** O corpo do `POST /topics` omite o que não foi declarado (vale o padrão do nó); o estado é preenchido pela resposta (`id`, `created_at`, `dead_letter_name`, `effective_*`), e o `plan` logo depois do `apply` é vazio  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueue`
  - `connectors/terraform/internal/provider/topics_test.go::TestTheQueueBodyCarriesOnlyWhatWasDeclared`
  - `connectors/terraform/internal/provider/topics_test.go::TestCreatingAQueueFillsTheStateFromTheServer`

---

### UC-IAC-003

**Caso:** A configuração do tópico é conferida no `plan`, antes de chegar ao nó ([40-terraform.md](40-terraform.md))  
**Então:** Regras do nome (caracteres, tamanho, sem o sufixo `-dead-letter`), faixas e tags são recusadas no `plan`; `idle_timeout` exige `volatile = true`; os `effective_*` são planejados a partir do campo que seguem, sem diferença falsa; `idle_timeout` não declarado é 600 numa fila volátil e `null` nas outras  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/provider_test.go::TestTheTopicNameRulesAreCheckedAtPlan`
  - `connectors/terraform/internal/provider/provider_test.go::TestIdleTimeoutNeedsAVolatileQueue`
  - `connectors/terraform/internal/provider/provider_test.go::TestTheEffectiveValuesArePlannedFromTheFieldTheyFollow`
  - `connectors/terraform/internal/provider/provider_test.go::TestIdleTimeoutNotDeclaredIsTheServerDefaultOnlyOnAVolatileQueue`

---

### UC-IAC-004

**Caso:** A mudança de um campo mutável da fila (`tags`, `ttl`, `max_deliveries`, `max_message_bytes`, `idle_timeout`) é aplicada no lugar ([40-terraform.md](40-terraform.md))  
**Então:** A atualização envia o estado declarado inteiro por `PUT /topics/{topic}` (sem `recreate`), então um campo tirado da configuração volta ao padrão do nó; um `201` (alguém removeu a fila entre a leitura e o `apply`) dá um aviso de que ela foi criada de novo  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueue`
  - `connectors/terraform/internal/provider/topics_test.go::TestUpdatingAQueueSendsTheWholeDeclaredStateByPut`
  - `connectors/terraform/internal/provider/topics_test.go::TestUpdatingAQueueSomeoneRemovedWarnsThatItWasCreatedAgain`

---

### UC-IAC-005

**Caso:** A mudança de um campo imutável da fila (`name`, `fifo`, `volatile`) ou do nome de um distribuidor ([40-terraform.md](40-terraform.md))  
**Então:** O `plan` mostra uma substituição (`-/+`): o tópico é removido (com a proteção do `force_destroy`) e criado de novo  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueue`

---

### UC-IAC-006

**Caso:** Uma fila alterada ou removida fora do Terraform (desvio) ([40-terraform.md](40-terraform.md))  
**Então:** A leitura traz o estado do nó, então o `plan` seguinte mostra a diferença a desfazer; uma fila que sumiu (`404`) sai do estado e o `plan` propõe criá-la  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueueDrift`
  - `connectors/terraform/internal/provider/topics_test.go::TestReadingAQueueThatIsGoneRemovesItFromTheState`

---

### UC-IAC-007

**Caso:** Import de um tópico pelo nome (`terraform import` ou o bloco `import {}`) ([40-terraform.md](40-terraform.md))  
**Então:** O estado importado dá `plan` vazio com a mesma configuração, e `force_destroy` começa `false`; importar um distribuidor como `taba_queue` (ou o contrário) ou uma fila de dead-letter é erro, não substituição  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueue`
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccImportWrongType`
  - `connectors/terraform/internal/provider/topics_test.go::TestReadingADistributorOrADeadLetterAsAQueueIsAnError`
  - `connectors/terraform/internal/provider/topics_test.go::TestReadingAQueueKeepsForceDestroyAndAnImportStartsWithFalse`

---

### UC-IAC-008

**Caso:** Remover ou substituir uma fila que ainda tem mensagens, com `force_destroy` ([40-terraform.md](40-terraform.md))  
**Então:** Sem `force_destroy` (o padrão) a remoção usa `DELETE /topics/{topic}?ifEmpty=true`, e uma fila ou dead-letter com mensagens é erro que diz quantas e as duas saídas (esvaziar, ou aplicar `force_destroy = true` antes); com `true`, `DELETE` comum; um tópico que já sumiu conta como removido  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccQueueForceDestroy`
  - `connectors/terraform/internal/provider/topics_test.go::TestRemovingAQueueOnlyIfEmptyUnlessForced`
  - `connectors/terraform/internal/provider/topics_test.go::TestAQueueWithMessagesIsNotRemovedAndTheErrorSaysHowToProceed`
  - `connectors/terraform/internal/provider/topics_test.go::TestRemovingATopicThatIsAlreadyGoneSucceeds`

---

### UC-IAC-009

**Caso:** Criar um tópico que já existe, com `create_or_update` desligado ([40-terraform.md](40-terraform.md))  
**Então:** O `409 topic.already-exists` é erro que nomeia as duas saídas: `import`, ou `create_or_update = true`  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithoutCreateOrUpdateAnExistingTopicIsAnErrorThatNamesBothWays`
  - `connectors/terraform/internal/provider/topics_test.go::TestAQueueThatAlreadyExistsIsAnErrorThatPointsToImport`

---

### UC-IAC-010

**Caso:** Uma criação cuja resposta foi `503 cluster.commit-timeout` e cuja nova tentativa recebe `409 topic.already-exists` ([40-terraform.md](40-terraform.md))  
**Então:** O provider lê o tópico e o assume como criação sua só se ele for o declarado (mesmo tipo e campos); senão o `409` é o erro  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/topics_test.go::TestACreationInterruptedByA503IsOursOnlyIfTheTopicIsWhatWasDeclared`

---

### UC-IAC-011

**Caso:** `taba_distributor` cria e altera um distribuidor ([40-terraform.md](40-terraform.md))  
**Então:** `prefixes` e `tags` mudam no lugar, os prefixos na ordem declarada; o `plan` depois de cada `apply` é vazio, e o import não dá diferença  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccDistributor`
  - `connectors/terraform/internal/provider/topics_test.go::TestADistributorIsCreatedAndUpdatedWithItsPrefixesInOrder`

---

### UC-IAC-012

**Caso:** As data sources `taba_topic`, `taba_topics`, `taba_token` e `taba_tokens` leem o que outra configuração gerencia ([40-terraform.md](40-terraform.md))  
**Então:** `taba_topics` filtra por fragmento do nome, tipo, tags e com ou sem as filas de dead-letter; `taba_tokens` lista por fragmento do nome, do mais antigo ao mais novo, e nunca um segredo  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccDataSources`
  - `connectors/terraform/internal/provider/tokens_test.go::TestTheTokensAreListedOldestFirst`
  - `connectors/terraform/internal/provider/topics_test.go::TestListingTopicsFiltersByTypeTagsAndDeadLetter`

---

### UC-IAC-013

**Caso:** `taba_token` cria um token de acesso ([40-terraform.md](40-terraform.md))  
**Então:** O corpo leva só o declarado (sem prazo e sem prefixos, ficam de fora); o segredo (`token`, sensível) só vem na resposta da criação e as leituras o mantêm no estado; o texto da data declarada é mantido enquanto for o mesmo instante  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccToken`
  - `connectors/terraform/internal/provider/tokens_test.go::TestCreatingATokenSendsTheDeclaredTokenAndKeepsTheSecret`
  - `connectors/terraform/internal/provider/tokens_test.go::TestATokenWithoutDeadlineOrPrefixesLeavesThemOut`
  - `connectors/terraform/internal/provider/tokens_test.go::TestReadingATokenKeepsTheSecretAndTheDeclaredDate`

---

### UC-IAC-014

**Caso:** Mudar ou perder um token gerenciado pelo Terraform ([40-terraform.md](40-terraform.md))  
**Então:** `name` e `expires_at` mudam no lugar por `PATCH` (só o que mudou; `null` tira o prazo) e o segredo é mantido; outras `permissions` ou `topic_prefixes` substituem o token; um token revogado fora sai do estado e é criado de novo; revogar um token que já sumiu é sucesso  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccToken`
  - `connectors/terraform/internal/provider/tokens_test.go::TestReadingATokenThatIsGoneRemovesItButAuthenticationOffIsAnError`
  - `connectors/terraform/internal/provider/tokens_test.go::TestUpdatingATokenPatchesOnlyWhatChanged`
  - `connectors/terraform/internal/provider/tokens_test.go::TestRevokingATokenAlreadyGoneSucceeds`

---

### UC-IAC-015

**Caso:** A configuração do token é conferida no `plan` ([40-terraform.md](40-terraform.md))  
**Então:** Um `expires_at` no passado (inclusive de um token que venceu) e `admin` com `topic_prefixes` são recusados no `plan`, antes de qualquer mudança; o mesmo instante escrito de outro jeito (`…00Z` e `…00.000Z`) não é mudança  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccTokenPastDeadlineIsRefusedAtPlan`
  - `connectors/terraform/internal/provider/tokens_test.go::TestTheTokenConfigurationIsCheckedAtPlan`
  - `connectors/terraform/internal/provider/tokens_test.go::TestTheSameInstantWrittenAnotherWayIsNotAChange`

---

### UC-IAC-016

**Caso:** Tokens num nó com a autenticação desligada, ou com um token do provider que não administra tokens ([40-terraform.md](40-terraform.md))  
**Então:** `404 route.not-found`, `401` e `403 auth.forbidden` viram erros com uma dica (ligar a autenticação, usar o token root); uma leitura com a autenticação desligada é erro e não tira o token do estado  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/tokens_test.go::TestTokensWithAuthenticationOffOrAWeakTokenGiveAHint`
  - `connectors/terraform/internal/provider/tokens_test.go::TestReadingATokenThatIsGoneRemovesItButAuthenticationOffIsAnError`

---

### UC-IAC-017

**Caso:** A criação de um token recebe `503 cluster.quorum-unavailable` (o dono da definição pode tê-lo criado e a resposta se perdeu) ([40-terraform.md](40-terraform.md))  
**Então:** O provider lista os tokens com o nome antes do `POST`; depois do `503` revoga o único token igual (nome, permissões, prefixos) que não estava nessa lista e tenta de novo, dentro do `retry_max_wait` (o `Retry-After` do nó, senão 1, 2, 4… s); dois candidatos ou mais: erro com os ids, nada revogado; orçamento gasto: erro depois de revogar (PRB-107)  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/tokens_test.go::TestALostCreationAnswerRevokesTheOrphanAndCreatesAgain`
  - `connectors/terraform/internal/provider/tokens_test.go::TestALostCreationAnswerWithTwoCandidatesRevokesNothing`
  - `connectors/terraform/internal/provider/tokens_test.go::TestLostCreationAnswersAreRepeatedWithinRetryMaxWaitAndStopAfterRevoking`
  - `connectors/terraform/internal/provider/tokens_test.go::TestALostCreationAnswerThenTheNodeIsBackCreatesTheToken`

---

### UC-IAC-018

**Caso:** `create_or_update` é definido no provider (atributo ou `TABA_CREATE_OR_UPDATE`) e em cada recurso ([40-terraform.md](40-terraform.md))  
**Então:** O valor do recurso vence o do provider, que vence o do ambiente; desligado por padrão; outro texto na variável é erro de configuração  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestCreateOrUpdateComesFromTheProviderOrTheEnvironmentAndTheResourceWins`

---

### UC-IAC-019

**Caso:** Com `create_or_update`, uma fila ou distribuidor é criado ou adotado por `PUT /topics/{topic}?recreate=if-empty` ([40-terraform.md](40-terraform.md))  
**Então:** Ausente: criado sem aviso. Existente: levado ao estado declarado (o não declarado volta ao padrão do nó) com o aviso "Took over". Um `503` diz que nada mudou; um `409 cluster.conflict` é repetido  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccCreateOrUpdateTopics`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAnExistingQueueIsTakenOverWithAPut`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAMissingQueueIsCreatedWithoutAWarning`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAPutRefusedForAMissingCountSaysNothingChanged`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAConflictIsRepeated`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAnExistingDistributorIsTakenOverWithAPut`

---

### UC-IAC-020

**Caso:** Com `create_or_update`, o tópico existente tem outro tipo, `fifo` ou `volatile` ([40-terraform.md](40-terraform.md))  
**Então:** Vazio (fila e dead-letter): recriado como declarado, com o aviso "Recreated". Com mensagens: `409 topic.not-empty` vira erro com as contagens e a dica de `import` + `force_destroy`, e o tópico não é tocado (a adoção nunca usa `recreate=always`)  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccCreateOrUpdateTopics`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateAnEmptyTopicOfAnotherKindIsRecreatedWithAWarning`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateATopicOfAnotherKindWithMessagesIsNotTouched`

---

### UC-IAC-021

**Caso:** Com `create_or_update`, um token é criado ou adotado pelo nome exato ([40-terraform.md](40-terraform.md))  
**Então:** Nenhum token com exatamente esse nome: criado. Um com as mesmas permissões e prefixos: adotado, o prazo corrigido por `PATCH` só se for outro instante, `token` nulo e aviso de que o segredo não volta (`-replace`). Um token que some antes do `PATCH`: erro pedindo um novo `apply`  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccCreateOrUpdateToken`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateATokenWithoutTheExactNameIsCreated`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestWithCreateOrUpdateTheOnlyTokenWithTheNameIsTakenOverWithoutTheSecret`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestATokenTakenOverGetsTheDeclaredDeadline`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestATokenThatDisappearsWhileTakenOverIsAnError`

---

### UC-IAC-022

**Caso:** Com `create_or_update`, o nome do token é ambíguo ([40-terraform.md](40-terraform.md))  
**Então:** Vários tokens com o nome, ou um com outras permissões ou prefixos: erro listando os ids (e as duas versões), nada alterado (PRB-106 é a corrida de dois `apply`)  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestSeveralTokensWithTheNameAreNotTakenOver`
  - `connectors/terraform/internal/provider/create_or_update_test.go::TestATokenWithOtherPermissionsOrPrefixesIsNotTakenOver`

---

### UC-IAC-023

**Caso:** Uma resposta de erro do nó com `details` ([40-terraform.md](40-terraform.md))  
**Então:** Cada detalhe vira uma linha `- campo: mensagem` do diagnóstico  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/topics_test.go::TestTheErrorDetailsAreShownAsLines`

---

### UC-IAC-024

**Caso:** Todo recurso e data source do provider Terraform tem um token Pulumi e está no schema ([41-pulumi.md](41-pulumi.md#recursos-e-funções))
**Então:** Um recurso ou data source que só o provider Terraform ganhou faz o teste falhar, por faltar no schema do Pulumi
**Nível:** K
**Testes:**
  - `connectors/pulumi/provider/resources_test.go::TestEveryTerraformResourceAndDataSourceIsMapped`

---

### UC-IAC-027

**Caso:** Nada tem nome automático no Pulumi ([41-pulumi.md](41-pulumi.md#sem-nomes-automáticos), D222)
**Então:** `name` é obrigatório em `Queue`, `Distributor` e `Token` e nenhum recurso declara autonaming, então o `createOrUpdate` acha o que existe pelo nome exato
**Nível:** K
**Testes:**
  - `connectors/pulumi/provider/resources_test.go::TestNoResourceHasAutonaming`

---

### UC-IAC-028

**Caso:** O que o provider Terraform marca como sensível é um segredo do Pulumi ([41-pulumi.md](41-pulumi.md#recursos-e-funções))
**Então:** O segredo de um token e o token da configuração do provider são `secret` no schema (`caCertPem` é um certificado público e não é)
**Nível:** K
**Testes:**
  - `connectors/pulumi/provider/resources_test.go::TestSensitiveFieldsAreSecrets`

---

### UC-IAC-029

**Caso:** A ordem de uma substituição no Pulumi ([41-pulumi.md](41-pulumi.md#substituição-e-rotação))
**Então:** Uma fila e um distribuidor são substituídos apagando primeiro (o nome é o id; criar primeiro falharia com `topic.already-exists`); um token é criado primeiro
**Nível:** K
**Testes:**
  - `connectors/pulumi/provider/resources_test.go::TestReplacementOrder`

---

### UC-IAC-035

**Caso:** A documentação do Terraform é adaptada ao Pulumi antes de converter os exemplos ([41-pulumi.md](41-pulumi.md#substituição-e-rotação), KI-038)
**Então:** O bloco `lifecycle` do exemplo do token e a frase sobre `terraform apply -replace` são reescritos com a documentação em LF ou em CRLF (um clone do Windows com `core.autocrlf`), então o conversor mantém o exemplo do `Token`
**Nível:** K
**Testes:**
  - `connectors/pulumi/provider/resources_test.go::TestDocsEditsRemoveTheLifecycleBlockWithAnyLineEnd`

---

### UC-IAC-036

**Caso:** O recurso `taba_stream` do provider Terraform (e do Pulumi, `taba.Stream`) ([40-terraform.md](40-terraform.md))  
**Então:** cria o stream com `partitions`, `ttl`, `max_bytes`, `max_message_bytes` e tags e o altera com `PUT /topics/{topic}`; o plano recusa menos partições (elas só crescem); ler um tópico de outro tipo é erro; `force_destroy = false` apaga com `ifEmpty=true`, então um stream que ainda tem registros fica (`409 topic.not-empty`)  
**Nível:** K  
**Testes:**
  - `connectors/terraform/internal/provider/stream_test.go::TestAStreamIsCreatedWithItsPartitionsAndUpdatedByPut`
  - `connectors/terraform/internal/provider/stream_test.go::TestTheStreamPartitionsOnlyGrowInThePlan`
  - `connectors/terraform/internal/provider/stream_test.go::TestReadingAQueueAsAStreamIsAnErrorAndAStreamWithRecordsIsKept`
  - `connectors/terraform/internal/provider/acceptance_test.go::TestAccStream`

---

## LOG: Streams: log particionado, offsets e grupos de consumidores

### UC-LOG-001

**Caso:** Um lote de stream é o RecordBatch v2 do Kafka byte a byte (CRC-32C, varints zigzag, chave e valor nulos, cabeçalhos, produtor idempotente); o primário escreve o offset base e a época no cabeçalho sem recalcular o CRC, e lotes seguidos recebem offsets seguidos ([53-streams.md](53-streams.md#armazenamento))  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::an_encoded_batch_decodes_back_with_its_records_headers_and_producer`
  - `src/storage/log/tests.rs::the_bytes_match_a_record_batch_v2_written_by_kafka`
  - `src/storage/log/tests.rs::appended_batches_get_consecutive_offsets_and_the_epoch_without_a_new_crc`

### UC-LOG-002

**Caso:** Um lote truncado, com bytes a mais, magic ou CRC errados, contagem de registros que não confere, um codec de compressão que o Kafka não tem ou a marca de transação ou de controle (D295) é recusado com o motivo; o decodificador nunca entra em pânico com entrada nenhuma (alvo de fuzz `stream_batch`)  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::malformed_batches_are_refused_with_the_reason`
  - `src/storage/log/tests.rs::compressed_and_transactional_batches_are_refused`
  - `src/storage/log/tests.rs::a_record_count_that_does_not_match_the_records_is_refused`
  - `src/storage/log/tests.rs::the_decoder_never_panics_on_arbitrary_bytes`
  - `src/engine/log/tests.rs::a_compressed_batch_is_stored_written_out_and_an_unknown_codec_is_refused`

### UC-LOG-003

**Caso:** Uma leitura por offset devolve lotes inteiros como estão no disco, a partir do lote que contém o offset, até o limite de bytes (no mínimo um lote) e nunca um lote no fim confirmado ou depois dele; o próprio fim é uma leitura vazia e um offset fora do log está fora da faixa  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::appended_batches_get_consecutive_offsets_and_the_epoch_without_a_new_crc`
  - `src/storage/log/tests.rs::a_read_returns_whole_batches_up_to_max_bytes_and_never_past_the_confirmed_end`

### UC-LOG-004

**Caso:** O segmento ativo é fechado por tamanho (`stream.segment.max-bytes`) e por idade (`stream.segment.max-age`); cada segmento tem o seu `.index` e `.timeindex`, e depois de um reinício um segmento fechado é lido pelo índice, carregado na primeira leitura  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::segments_roll_by_size_and_a_closed_segment_is_read_through_its_index_after_a_restart`
  - `src/storage/log/tests.rs::a_segment_rolls_by_age`

### UC-LOG-005

**Caso:** O offset de um instante é o primeiro registro com timestamp nele ou depois dele, achado pelo índice de tempo; depois de todos os registros não há nenhum  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::the_offset_for_a_time_is_the_first_record_at_or_after_it`

### UC-LOG-006

**Caso:** Quando o log abre, os lotes depois do ponto de recuperação (`partition.meta`) têm o CRC conferido: um lote incompleto ou ruim ali é cortado e o log continua dele; um lote ruim antes do ponto de recuperação é corrupção e a abertura falha  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::an_incomplete_batch_at_the_end_is_cut_when_the_log_opens`
  - `src/storage/log/tests.rs::a_bad_batch_after_the_recovery_point_cuts_the_log_and_before_it_fails_the_open`

### UC-LOG-007

**Caso:** A retenção apaga segmentos fechados inteiros, do mais antigo, por idade (`ttl`) e por tamanho (`maxBytes`, guardando pelo menos esse tanto); o segmento ativo sempre fica e um offset antes do novo início fica fora da faixa  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::retention_removes_closed_segments_by_age_and_by_size_never_the_active_one`
  - `src/engine/log/tests.rs::removing_the_topic_deletes_its_partition_folders`

### UC-LOG-008

**Caso:** O histórico de épocas no `partition.meta` diz onde uma época termina (o início da seguinte, ou o fim do log); um corte volta a uma fronteira de lote (o lote que contém o offset sai inteiro), esquece as épocas depois dele e sobrevive a um reinício  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::the_epoch_history_says_where_an_epoch_ends_and_a_truncation_cuts_back_to_a_batch`

### UC-LOG-009

**Caso:** Uma réplica grava os bytes buscados do primário só onde o próprio log termina, com os offsets e as épocas que o primário deu; um buraco ou um CRC ruim não grava nada  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::a_replica_appends_the_primary_bytes_only_where_its_log_ends`

### UC-LOG-010

**Caso:** O `id` de um registro não é gravado: é um GUID v7 montado do timestamp (o instante), da partição (`rand_a`) e do offset (`rand_b`), sempre o mesmo, e a partição e o offset voltam dele  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::a_record_id_is_a_guid_v7_that_carries_its_time_partition_and_offset`

### UC-LOG-011

**Caso:** A partição de um registro é a que o pedido diz; senão, o `murmur2` da chave, como o cliente Java do Kafka calcula; senão, a próxima da vez  
**Nível:** U  
**Testes:**
  - `src/engine/log/tests.rs::murmur2_matches_the_kafka_java_client`
  - `src/engine/log/tests.rs::the_partition_is_the_explicit_one_the_key_s_or_the_next_in_turn`

### UC-LOG-012

**Caso:** Uma publicação num stream recebe offsets seguidos, e uma leitura devolve os registros com chave, cabeçalhos e tipo de mídia (um tipo que não seja JSON viaja no cabeçalho reservado `taba.content-type`)  
**Nível:** U  
**Testes:**
  - `src/engine/log/tests.rs::a_publication_gets_offsets_and_a_read_returns_the_records_with_their_headers`
  - `src/engine/log/tests.rs::a_content_type_other_than_json_travels_in_a_reserved_header`

### UC-LOG-013

**Caso:** Uma leitura a partir de um offset fora do log é `416 stream.offset-out-of-range` com os limites da partição, e uma leitura no fim espera (long polling) o próximo registro confirmado  
**Nível:** U  
**Testes:**
  - `src/engine/log/tests.rs::an_offset_outside_the_log_is_out_of_range_with_its_limits`
  - `src/engine/log/tests.rs::a_read_at_the_end_waits_for_the_next_record`

### UC-LOG-014

**Caso:** O lote de um produtor idempotente enviado de novo é escrito uma vez só e respondido com os mesmos offsets; um lote que pula uma sequência é `409 stream.out-of-order-sequence`  
**Nível:** U  
**Testes:**
  - `src/engine/log/tests.rs::an_idempotent_producer_writes_a_repeated_batch_once_and_refuses_a_gap`

### UC-LOG-015

**Caso:** Com `acks=none` a publicação é respondida sem offsets  
**Nível:** U  
**Testes:**
  - `src/engine/log/tests.rs::acks_none_answers_without_offsets`

### UC-LOG-016

**Caso:** Um stream é criado por `POST /topics` com as partições, que só aumentam; `partitions` é recusado numa fila  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::a_stream_is_created_with_its_partitions_which_only_grow`

### UC-LOG-017

**Caso:** Um registro é publicado com `POST /topics/{topic}/messages` (`201` com `id`, `partition` e `offset`) e lido de novo por partição e offset, quantas vezes quiser; parâmetros de fila sem sentido num stream são recusados  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::a_record_is_published_and_read_back_by_partition_and_offset`

### UC-LOG-018

**Caso:** Os registros de um `groupId` caem sempre na mesma partição, e um stream de várias partições é lido com `partition`  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::the_same_group_id_always_lands_on_the_same_partition`

### UC-LOG-019

**Caso:** `acks=none` responde `202`, `acks=leader` `201`, e um `acks` desconhecido é `400`  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::acks_none_answers_202_and_an_unknown_acks_is_refused`

### UC-LOG-020

**Caso:** `POST /topics/{topic}/messages/batch` num stream publica os itens de cada partição num lote, com um resultado por item  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::a_batch_of_items_is_published_with_one_result_per_item`

### UC-LOG-021

**Caso:** Bytes de RecordBatch v2 (`application/vnd.taba.batch`) são publicados e lidos como estão; bytes que não são um lote são recusados inteiros  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::record_batch_bytes_are_published_and_read_as_they_are`

### UC-LOG-022

**Caso:** Um grupo de consumidores lê com empréstimo, continua do cursor, e o ack move o offset confirmado para depois daquele registro e dos anteriores; um membro que saiu perde o empréstimo e o recibo antigo é `409`  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::a_consumer_group_reads_and_its_ack_moves_the_committed_offset`

### UC-LOG-023

**Caso:** `PUT /topics/{topic}/offsets` move um grupo para um offset por partição ou para `earliest`, e os membros leem dali  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::a_group_is_moved_to_earliest_or_to_an_offset`

### UC-LOG-024

**Caso:** Um distribuidor com um stream como alvo exato põe um registro nele, ao lado das cópias nas filas, na publicação unitária e em lote (em ordem); um lote também alcança os destinos explícitos de um distribuidor com uma fila por prefixo  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::a_distributor_puts_a_copy_in_a_stream_target`
  - `tests/stream_topic.rs::a_batch_on_a_distributor_puts_its_copies_in_a_stream_target_in_order`
  - `tests/stream_topic.rs::a_batch_on_a_distributor_reaches_the_targets_besides_its_only_prefix_queue`

### UC-LOG-025

**Caso:** Um produtor idempotente de `POST /topics/{topic}/producers` envia um lote duas vezes e o segundo é uma duplicata `200` com os mesmos offsets  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::an_idempotent_producer_s_repeated_batch_is_a_duplicate`

### UC-LOG-026

**Caso:** Uma leitura fora do log é `416` com `stream.offset-out-of-range`, e as rotas de stream respondem `409` numa fila  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::an_offset_outside_the_log_is_416_with_its_limits`

### UC-LOG-027

**Caso:** Uma chamada de stream entre nós que não pode ser lida é recusada, e uma leitura com long polling espera mais que uma chamada simples  
**Nível:** U  
**Testes:**
  - `src/cluster/streams/tests.rs::a_stream_call_that_cannot_be_read_is_refused`
  - `src/cluster/streams/tests.rs::a_long_polling_read_waits_longer_than_a_plain_call`

### UC-LOG-028

**Caso:** Uma publicação em qualquer nó chega ao primário da partição e toda réplica a copia por fetch; qualquer nó lê toda partição  
**Nível:** C  
**Testes:**
  - `tests/stream_cluster.rs::a_publication_on_any_node_reaches_the_primary_and_every_replica`

### UC-LOG-029

**Caso:** Uma publicação com quorum só é respondida quando `write.quorum` donos têm o registro, e o fim confirmado do primário cobre todo registro respondido  
**Nível:** C  
**Testes:**
  - `tests/stream_cluster.rs::a_quorum_publication_answers_only_when_the_quorum_has_the_record`

### UC-LOG-030

**Caso:** Um stream só é criado quando todo nó roda uma versão que conhece o tipo (`409 cluster.conflict` com `Retry-After`); uma fila não é segurada  
**Nível:** C  
**Testes:**
  - `tests/stream_cluster.rs::a_stream_waits_until_every_node_runs_the_version_that_knows_it`

### UC-LOG-031

**Caso:** Os membros de um grupo de consumidores que pedem por nós diferentes dividem as partições entre si  
**Nível:** C  
**Testes:**
  - `tests/stream_cluster.rs::a_consumer_group_on_any_node_shares_the_partitions`

### UC-LOG-032

**Caso:** Um nó que entra copia uma partição do nó mais adiantado antes de liderá-la, e escreve depois do que copiou  
**Nível:** C  
**Testes:**
  - `tests/stream_cluster.rs::a_node_that_joins_copies_a_partition_before_leading_it`

### UC-LOG-033

**Caso:** Um primário em drain espera as réplicas e sai; toda partição é lida inteira nos nós que ficam  
**Nível:** C  
**Testes:**
  - `tests/stream_cluster.rs::a_drained_primary_hands_its_partitions_to_the_replicas`

### UC-LOG-034

**Caso:** Quando um primário é excluído, uma réplica toma posse com todo registro confirmado e a escrita continua  
**Nível:** U, C  
**Testes:**
  - `tests/stream_cluster.rs::when_a_primary_is_excluded_a_replica_takes_over_with_every_confirmed_record`
  - `src/cluster/streams/tests.rs::a_node_that_was_just_excluded_tells_its_clients_to_try_again`

### UC-LOG-035

**Caso:** Um nó que parte no mesmo disco acha as partições onde estavam e continua depois delas; um nó que não lidera uma partição serve a leitura de alcance de um novo primário  
**Nível:** U  
**Testes:**
  - `src/engine/log/tests.rs::a_node_started_on_the_same_disk_finds_its_partitions_where_they_were`
  - `src/engine/log/tests.rs::a_catch_up_read_is_served_by_a_node_that_does_not_lead`

### UC-LOG-036

**Caso:** As métricas mostram, no primário, o fim e o fim confirmado de cada partição e o atraso de cada grupo de consumidores  
**Nível:** I  
**Testes:**
  - `tests/stream_topic.rs::the_metrics_show_the_partition_ends_and_each_group_s_lag`

### UC-LOG-037

**Caso:** `DELETE /topics/{topic}?ifEmpty=true` de um stream, ou `PUT ?recreate=if-empty` com outro campo imutável, também enquanto o quórum não confirmou os registros dele (como logo depois de o primário reiniciar)  
**Então:** um stream que ainda retém registros (o log de alguma partição guarda um, confirmado ou não) é `409 topic.not-empty` e fica; um vazio é apagado ou recriado  
**Nível:** I, C  
**Testes:**
  - `tests/stream_topic.rs::delete_if_empty_keeps_a_stream_that_retains_records`
  - `tests/stream_topic.rs::put_with_recreate_if_empty_keeps_a_stream_that_retains_records`
  - `tests/stream_cluster.rs::delete_if_empty_keeps_a_stream_whose_records_the_quorum_has_not_confirmed`

### UC-LOG-038

**Caso:** Uma passagem de compactação numa partição com vários registros das mesmas chaves
**Então:** só o registro mais novo de cada chave fica, offsets e lotes ficam no lugar, a passagem para no fim confirmado e um log com muitas chaves é compactado em várias passagens
**Nível:** U
**Testes:**
  - `src/storage/log/tests.rs::compaction_keeps_the_newest_record_of_each_key_without_moving_offsets`
  - `src/storage/log/tests.rs::compaction_waits_for_the_confirmed_end_and_takes_several_passes_with_few_keys`

### UC-LOG-039

**Caso:** Um tombstone numa partição compactada
**Então:** ele remove os registros mais velhos da chave e sai numa passagem posterior, depois da retenção do tombstone
**Nível:** U
**Testes:**
  - `src/storage/log/tests.rs::a_tombstone_removes_its_key_and_goes_later_itself`

### UC-LOG-040

**Caso:** O nome de um segmento de stream no bucket
**Então:** diz o primeiro e o último offset, o timestamp mais novo e a época, sob o tópico, o id dele e a partição
**Nível:** U
**Testes:**
  - `src/storage/backup/keys/tests.rs::a_stream_segment_name_says_what_it_covers`

### UC-LOG-041

**Caso:** Uma parada planejada de um cluster com streams e um grupo de consumidores, e uma partida com os discos vazios
**Então:** os registros e o offset confirmado do grupo voltam do bucket, e as partições recebem registros novos depois deles
**Nível:** C
**Testes:**
  - `tests/backup.rs::a_planned_stop_sends_the_streams_and_the_next_start_restores_them`

### UC-LOG-042

**Caso:** Um stream em camadas cujos segmentos velhos saíram do disco
**Então:** os registros são lidos do bucket; com o S3 fora essa leitura é `503 stream.remote-unavailable`, e os registros do disco são lidos
**Nível:** I
**Testes:**
  - `tests/backup.rs::a_tiered_stream_reads_from_the_bucket_what_left_the_disk`

### UC-LOG-043

**Caso:** Um stream com `maxBytes` salvo no bucket e depois apagado
**Então:** os objetos velhos saem do bucket e o mais novo fica; apagar o tópico remove todos
**Nível:** I
**Testes:**
  - `tests/backup.rs::the_bucket_applies_the_stream_s_retention_and_keeps_the_newest_object`

### UC-LOG-044

**Caso:** Um disco cheio num cluster com streams já no bucket
**Então:** cada nó solta os segmentos velhos e os registros continuam sendo lidos
**Nível:** C
**Testes:**
  - `tests/backup.rs::a_full_disk_drops_the_stream_segments_the_bucket_has`

### UC-LOG-045

**Caso:** Os offsets dos grupos numa réplica e depois de uma restauração
**Então:** um grupo que o primário informa não é esquecido, um restaurado conta como movido agora, e uma cópia antiga não desfaz um reposicionamento
**Nível:** U
**Testes:**
  - `src/engine/log/tests.rs::a_replica_keeps_the_groups_its_primary_reports_and_a_restore_counts_them_as_moved`

### UC-LOG-046

**Caso:** Um stream compactado escrito com chaves e um tombstone
**Então:** um registro sem chave é recusado, a compactação deixa o mais novo de cada chave no offset dele, e um grupo de consumidores lê passando pelo que saiu
**Nível:** I
**Testes:**
  - `tests/stream_topic.rs::a_compacted_stream_keeps_the_last_record_of_each_key`

### UC-LOG-047

**Caso:** `cleanupPolicy`, `localTtl` e `localMaxBytes` na criação e na mudança de um stream
**Então:** combinações inválidas, camadas sem o backup e a troca da política são recusadas
**Nível:** I
**Testes:**
  - `src/engine/topics/tests.rs::the_fields_of_a_compacted_and_of_a_tiered_stream_are_checked_together`
  - `tests/stream_topic.rs::the_cleanup_policy_and_the_tiered_fields_are_checked`

### UC-LOG-048

**Caso:** Um disco acima de `backup.disk.evict-above` que volta ao alvo depois que alguns segmentos de stream saem
**Então:** o despejo para ali, os outros segmentos ficam no disco e todo registro é lido
**Nível:** I
**Testes:**
  - `tests/backup.rs::the_eviction_of_stream_segments_stops_at_the_target`

### UC-LOG-049

**Caso:** Um lote comprimido com gzip, snappy (enquadramento xerial ou um bloco cru), lz4 ou zstd é conferido pelo CRC e guardado como o mesmo lote com os registros por extenso (atributos sem codec, tamanho e CRC novos, os mesmos offsets e produtor); registros que não descomprimem são recusados, e um lote que infla além do limite para no limite (D349, [53-streams.md](53-streams.md#armazenamento))  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::a_compressed_batch_becomes_the_same_batch_with_its_records_written_out`
  - `src/storage/log/tests.rs::a_compressed_batch_that_does_not_decompress_or_inflates_past_the_limit_is_refused`
  - `src/engine/log/tests.rs::a_compressed_batch_is_stored_written_out_and_an_unknown_codec_is_refused`

### UC-LOG-050

**Caso:** O offset confirmado de um grupo é respondido com o quórum e sobrevive à perda do primário da sua partição, para frente e também quando um reset o levou para trás (D380) ([53-streams.md](53-streams.md#grupos-de-consumidores))  
**Nível:** C  
**Testes:**
  - `tests/stream_cluster.rs::a_groups_offset_is_answered_with_the_quorum_and_survives_its_primary_in_both_directions`

### UC-LOG-051

**Caso:** Cada movimento de um grupo tem uma versão (época, sequência): um primário novo fica com a mais recente que encontra, uma cópia segue o seu primário até para trás, e o arquivo de offsets de uma versão anterior é lido (D380) ([53-streams.md](53-streams.md#grupos-de-consumidores))  
**Nível:** U  
**Testes:**
  - `src/engine/log/tests.rs::a_new_primary_keeps_the_latest_move_of_each_group_and_a_copy_follows_its_primary`
  - `src/engine/log/tests.rs::the_offsets_file_reads_back_with_its_versions_and_without_them`

### UC-LOG-052

**Caso:** Uma réplica que tem registros de uma época que o primário nunca teve os corta e se alcança ([53-streams.md](53-streams.md))  
**Nível:** U  
**Testes:**
  - `src/engine/log/tests.rs::a_replica_with_an_epoch_the_primary_never_had_cuts_it_and_catches_up`

### UC-LOG-053

**Caso:** Uma transação aberta segura o fim estável da partição até o seu marcador ser confirmado; uma abortada fica fora das leituras confirmadas e é listada para os clientes Kafka ([55-transacoes.md](55-transacoes.md#num-stream))  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::an_open_transaction_holds_the_stable_end_until_its_marker_is_confirmed`
  - `src/storage/log/tests.rs::an_aborted_transaction_is_left_out_and_listed`

### UC-LOG-054

**Caso:** Os produtores e as transações de uma partição são o que o seu log diz: voltam quando ele abre de novo, a partir do último retrato, e um corte do log desfaz o fim de uma transação ([55-transacoes.md](55-transacoes.md#num-stream))  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::the_producers_and_the_transactions_come_back_when_the_log_opens_again`
  - `src/storage/log/tests.rs::a_cut_takes_back_the_end_of_a_transaction`

### UC-LOG-055

**Caso:** A compactação descarta os registros de uma transação abortada e mantém os marcadores ([53-streams.md](53-streams.md#compactação))  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::compaction_drops_what_was_aborted_and_keeps_the_markers`

### UC-LOG-056

**Caso:** O lote que uma transação nativa já gravou é reencontrado no log, mesmo depois de o seu produtor sair da memória: aplicá-lo duas vezes o grava uma ([55-transacoes.md](55-transacoes.md#como-funciona))  
**Nível:** U  
**Testes:**
  - `src/storage/log/tests.rs::the_batch_of_a_one_batch_producer_is_found_in_the_log`
  - `src/engine/log/tests.rs::the_producers_of_the_transactions_of_one_millisecond_do_not_repeat`

## TRX: Transações

### UC-TRX-001

**Caso:** O que um coordenador lembra é o que o seu log diz depois de um reinício ([55-transacoes.md](55-transacoes.md#como-funciona))  
**Nível:** U  
**Testes:**
  - `src/engine/txn/tests.rs::the_state_is_what_the_log_says_after_a_restart`

### UC-TRX-002

**Caso:** A geração de um grupo de consumidores só cresce: um membro que saiu e voltou está numa posterior, nos grupos que o Taba divide e nos liderados por um membro (D381) ([55-transacoes.md](55-transacoes.md))  
**Nível:** U  
**Testes:**
  - `src/engine/txn/tests.rs::a_member_that_left_and_came_back_is_in_a_later_generation`
  - `src/engine/txn/tests.rs::a_group_led_by_a_member_has_increasing_generations_too`

### UC-TRX-003

**Caso:** As gerações continuam de onde estavam quando o seu coordenador se perde (D381) ([55-transacoes.md](55-transacoes.md))  
**Nível:** C  
**Testes:**
  - `tests/transactions_cluster.rs::the_generations_go_on_from_where_they_were_when_their_coordinator_is_lost`

### UC-TRX-004

**Caso:** Uma transação consome de uma fila e publica numa fila, numa fila FIFO, num distribuidor e num stream; repetida com o mesmo id responde o mesmo e nada é publicado duas vezes; com outro conteúdo é `409 transaction.id-conflict` ([55-transacoes.md](55-transacoes.md))  
**Nível:** I  
**Testes:**
  - `tests/transactions.rs::a_transaction_consumes_from_a_queue_and_publishes_to_every_kind_of_topic_once`

### UC-TRX-005

**Caso:** Um item inválido recusa a transação inteira, com o seu lugar em `details`, e nada acontece ([55-transacoes.md](55-transacoes.md))  
**Nível:** I  
**Testes:**
  - `tests/transactions.rs::an_item_that_is_refused_refuses_the_whole_transaction`

### UC-TRX-006

**Caso:** Uma mensagem que já não é do consumidor aborta a transação (`409 transaction.aborted`): nada é publicado e as outras mensagens seguem com os seus recibos ([55-transacoes.md](55-transacoes.md))  
**Nível:** I  
**Testes:**
  - `tests/transactions.rs::a_message_that_is_no_longer_the_consumers_aborts_and_the_others_go_back`

### UC-TRX-007

**Caso:** `release` devolve a mensagem, pronta na hora, e `deadLetter` a leva para a dead-letter da fila, junto com o resto da transação ([55-transacoes.md](55-transacoes.md))  
**Nível:** I  
**Testes:**
  - `tests/transactions.rs::a_message_can_be_given_back_or_sent_to_the_dead_letter`

### UC-TRX-008

**Caso:** Uma mensagem presa cujo prazo venceu não é entregue a ninguém até se saber o resultado da sua transação (D374, D378) ([55-transacoes.md](55-transacoes.md))  
**Nível:** I  
**Testes:**
  - `tests/transactions.rs::a_held_message_is_nobodys_until_its_transaction_is_known`

### UC-TRX-009

**Caso:** Depois de `transactions.retention` a transação é esquecida e o seu id é recusado (`400 transaction.expired`), não executado de novo ([55-transacoes.md](55-transacoes.md))  
**Nível:** I  
**Testes:**
  - `tests/transactions.rs::a_transaction_is_forgotten_after_its_retention`

### UC-TRX-010

**Caso:** As permissões e os prefixos do token são conferidos em cada tópico da transação, e só o token que a mandou, ou um `admin`, vê o resultado ([55-transacoes.md](55-transacoes.md))  
**Nível:** I  
**Testes:**
  - `tests/transactions.rs::the_permissions_are_the_ones_of_each_topic_and_only_the_sender_sees_the_outcome`

### UC-TRX-011

**Caso:** Uma transação mandada a qualquer nó, e o seu resultado perguntado a qualquer outro, são os mesmos ([55-transacoes.md](55-transacoes.md))  
**Nível:** C  
**Testes:**
  - `tests/transactions_cluster.rs::a_transaction_is_the_same_from_every_node`

### UC-TRX-012

**Caso:** Uma transação decidida por um coordenador que caiu antes de aplicá-la é aplicada pelo seguinte ([55-transacoes.md](55-transacoes.md))  
**Nível:** C  
**Testes:**
  - `tests/transactions_cluster.rs::a_decided_transaction_is_applied_by_the_next_coordinator`
  - `tests/transactions_cluster.rs::an_ack_that_reached_one_copy_before_its_coordinator_was_lost_does_not_hold_the_message_forever`

### UC-TRX-013

**Caso:** Uma transação cujo coordenador se perdeu antes de decidir não foi confirmada: as mensagens dela voltam, e a mesma chamada pode ser reenviada ([55-transacoes.md](55-transacoes.md))  
**Nível:** C  
**Testes:**
  - `tests/transactions_cluster.rs::a_transaction_whose_coordinator_was_lost_before_deciding_can_be_sent_again`

### UC-TRX-014

**Caso:** Um processo que reinicia com o seu disco entra no cluster com as transações em uso, e participa delas ([55-transacoes.md](55-transacoes.md))  
**Nível:** C  
**Testes:**
  - `tests/transactions_cluster.rs::a_process_that_restarts_with_its_disk_joins_while_the_transactions_are_in_use`

### UC-TRX-015

**Caso:** Uma transação que fica aberta entre chamadas (Kafka) aparece em todas as partições ou em nenhuma ([55-transacoes.md](55-transacoes.md))  
**Nível:** U  
**Testes:**
  - `src/engine/txn/open_tests.rs::a_transaction_shows_in_every_partition_or_in_none`

### UC-TRX-016

**Caso:** Um lote transacional numa partição que não foi acrescentada à transação aberta é recusado ([55-transacoes.md](55-transacoes.md))  
**Nível:** U  
**Testes:**
  - `src/engine/txn/open_tests.rs::a_batch_outside_the_open_transaction_is_refused`

### UC-TRX-017

**Caso:** Quem começa de novo com o mesmo `transactional.id` barra a instância anterior e aborta o que ela tinha aberto ([55-transacoes.md](55-transacoes.md))  
**Nível:** U  
**Testes:**
  - `src/engine/txn/open_tests.rs::whoever_starts_again_fences_the_last_instance_and_aborts_what_it_had_open`

### UC-TRX-018

**Caso:** Uma transação aberta há mais tempo que o seu prazo é abortada e o seu produtor barrado ([55-transacoes.md](55-transacoes.md))  
**Nível:** U  
**Testes:**
  - `src/engine/txn/open_tests.rs::a_transaction_open_for_longer_than_its_timeout_is_aborted`

### UC-TRX-019

**Caso:** Os offsets mandados numa transação se movem com o commit dela, e até lá estão pendentes para quem os lê ([55-transacoes.md](55-transacoes.md))  
**Nível:** U  
**Testes:**
  - `src/engine/txn/open_tests.rs::the_offsets_move_with_the_commit_and_are_pending_until_then`

### UC-TRX-020

**Caso:** A transação de um produtor decidida por um coordenador que caiu é concluída pelo seguinte, em todas as partições ([55-transacoes.md](55-transacoes.md))  
**Nível:** C  
**Testes:**
  - `src/engine/txn/open_tests.rs::a_decided_transaction_is_applied_by_the_next_coordinator`
  - `tests/transactions_cluster.rs::an_open_transaction_survives_the_loss_of_its_coordinator_and_of_the_partitions_it_led`

### UC-TRX-021

**Caso:** Uma transação aberta numa partição que nenhum coordenador conhece é abortada ali, para não segurar os leitores para sempre ([55-transacoes.md](55-transacoes.md))  
**Nível:** U  
**Testes:**
  - `src/engine/txn/open_tests.rs::an_open_transaction_no_coordinator_knows_is_aborted_in_the_partition`

### UC-TRX-022

**Caso:** Uma transação move o offset de um grupo de consumidores num stream junto com o que publica; uma posse que acabou a aborta ([55-transacoes.md](55-transacoes.md))  
**Nível:** I  
**Testes:**
  - `tests/transactions.rs::a_transaction_moves_the_offsets_of_a_group_with_what_it_publishes`

### UC-TRX-023

**Caso:** Uma transação aberta sobrevive à perda do seu coordenador e das partições que aquele nó liderava: ainda pode ser confirmada, e os leitores a veem inteira ([55-transacoes.md](55-transacoes.md))  
**Nível:** C  
**Testes:**
  - `tests/transactions_cluster.rs::an_open_transaction_survives_the_loss_of_its_coordinator_and_of_the_partitions_it_led`

### UC-TRX-024

**Caso:** Sob uma sequência de falhas sorteada de uma semente (isolamento, partições, respostas perdidas, enlaces com perda, um nó mudo), clientes que movem mensagens de uma fila para uma fila e para um stream em transações deixam exatamente uma saída em cada lugar para cada entrada confirmada ([37-garantias.md](37-garantias.md#transações-sob-caos))  
**Nível:** C  
**Testes:**
  - `tests/chaos_transactions.rs::seed_1_applies_every_transaction_once_and_whole`
  - `tests/chaos_transactions.rs::seed_2_applies_every_transaction_once_and_whole`
  - `tests/chaos_transactions.rs::seed_3_applies_every_transaction_once_and_whole`
  - `tests/chaos_transactions.rs::a_range_of_seeds_applies_every_transaction_once_and_whole`

### UC-TRX-025

**Caso:** `GET /transactions` lista as últimas transações do cluster, de todas as origens (nativa, RabbitMQ e Kafka): o que está em andamento, nunca cortado pelo limite, e as que acabaram, da mais nova para a mais antiga, cada uma com o estado, os tópicos e o motivo de uma abortada; só um token `admin` lista ([55](55-transacoes.md#a-lista))  
**Nível:** N  
**Testes:**
  - `tests/transactions.rs::the_last_transactions_are_listed_the_newest_first_with_how_each_one_ended`
  - `tests/transactions.rs::only_an_admin_lists_the_transactions_of_everybody`
  - `src/engine/txn/summary_tests.rs::what_is_in_progress_is_never_cut_by_what_ended`
  - `tests/transactions_cluster.rs::a_transaction_is_the_same_from_every_node`
  - `tests/transactions_cluster.rs::a_decided_transaction_is_applied_by_the_next_coordinator`
  - `tests/gateway_kafka.rs::an_open_transaction_is_listed_and_described_with_its_partitions_and_producer`
  - `tests/gateway_amqp.rs::a_channel_with_tx_select_publishes_and_acknowledges_at_the_commit`

### UC-TRX-026

**Caso:** `GET /transactions/{id}` diz o que há numa transação, na ordem do pedido e sem o conteúdo: as mensagens recebidas e a sua ação, os offsets movidos e, de uma abortada, também as publicações que não aconteceram ([55](55-transacoes.md#uma-só-chamada))  
**Nível:** N, C  
**Testes:**
  - `tests/transactions.rs::a_transaction_consumes_from_a_queue_and_publishes_to_every_kind_of_topic_once`
  - `tests/transactions.rs::a_message_that_is_no_longer_the_consumers_aborts_and_the_others_go_back`
  - `tests/transactions.rs::a_transaction_moves_the_offsets_of_a_group_with_what_it_publishes`
  - `tests/transactions_cluster.rs::a_transaction_is_the_same_from_every_node`

## Fontes e provas

- Os casos vieram de `doc/20a`, `20b` e `20c` (o catálogo histórico, removido no commit `efeb47a`); os testes, das linhas `/// UC:` do código. O teste `crates/taba-node/tests/uc_coverage.rs` confere os códigos.
- Os casos `UC-BKP` (backup em S3) não vêm do catálogo histórico: foram escritos à mão neste arquivo, no mesmo formato, e a lista de testes de cada um é conferida por `uc_coverage`.
- Os casos `UC-BNC` (benchmark local) foram escritos à mão neste arquivo; os testes deles são arquivos Node.js em `bench/`, que o `uc_coverage` também lê.
- Os casos `UC-IAC` (providers Terraform, OpenTofu e Pulumi) foram escritos à mão neste arquivo; os testes deles são arquivos Go em `connectors/terraform/internal/provider/` e `connectors/pulumi/provider/` (os unitários com servidor falso e os de aceitação, que só rodam contra um nó real com `TF_ACC=1`), que o `uc_coverage` também lê.
- Mantido à mão: um teste novo que cita um caso entra no cartão dele ([26-casos-de-uso.md](26-casos-de-uso.md)).
### UC-GTW-031

**Caso:** O codec AMQP 0-9-1 lê e escreve frames, métodos, tabelas de campos de todos os tipos (bits juntos em um octeto, tabelas aninhadas até profundidade 16) e cabeçalhos de conteúdo; um frame espera seus bytes, e entrada truncada ou malformada é erro e nunca pânico; na porta, bytes que não são AMQP fecham a conexão com `501 frame-error` ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Nível:** U, I  
**Testes:**
  - `src/gateway/amqp/codec/tests.rs::a_field_table_of_every_type_round_trips_with_its_types`
  - `src/gateway/amqp/codec/tests.rs::bits_share_an_octet_and_a_field_after_them_starts_a_new_one`
  - `src/gateway/amqp/codec/tests.rs::a_frame_waits_for_its_bytes_and_a_bad_one_is_an_error`
  - `src/gateway/amqp/codec/tests.rs::a_content_header_keeps_every_property`
  - `src/gateway/amqp/codec/tests.rs::truncated_or_malformed_input_is_an_error_and_never_a_panic`
  - `tests/gateway_amqp.rs::a_frame_that_is_not_amqp_closes_the_connection_with_an_error`

### UC-GTW-032

**Caso:** A senha AMQP (PLAIN ou AMQPLAIN) é um token do Taba e o usuário é ignorado; token inválido responde `403 access-refused`; o único virtual host é `/` e outro responde `530 not-allowed`; a identidade lê as permissões e os prefixos de tópico de `/auth/me`, e uma identidade revogada com a conexão aberta fecha a conexão com `320` na próxima revalidação ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Nível:** U, I  
**Testes:**
  - `src/gateway/amqp/connection/tests.rs::the_password_is_read_from_plain_and_amqplain`
  - `src/gateway/connection/auth/tests.rs::the_identity_reads_permissions_and_prefixes_like_the_client_api`
  - `tests/gateway_amqp.rs::the_password_is_a_taba_token_and_only_the_vhost_slash_exists`

### UC-GTW-033

**Caso:** As entregas de um canal são numeradas pelo delivery tag e liquidadas em lotes da API de cliente (ack, devolução, renovação da visibilidade, dead-letter); `multiple` leva todos os tags até o informado; um canal ou conexão que fecha devolve na hora toda mensagem que não confirmou, marcada como reentregue ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Nível:** U, I  
**Testes:**
  - `src/gateway/connection/session/tests.rs::deliveries_are_numbered_and_taken_one_up_to_or_all`
  - `src/gateway/connection/session/tests.rs::each_settlement_is_one_batch_call_of_the_client_api`
  - `tests/gateway_amqp.rs::a_closed_channel_gives_back_what_it_did_not_acknowledge`
  - `tests/gateway_amqp.rs::a_server_named_queue_is_gone_when_close_ok_arrives`

### UC-GTW-034

**Caso:** A camada de conexão compartilhada pelo gateway AMQP (e o futuro MQTT) recusa conexões acima de `max-connections` e rajadas acima de `accept-rate`, registra `taba.gateway.connection.*` e, quando o nó drena, fecha toda conexão com `connection.close 320` ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Nível:** U, I  
**Testes:**
  - `src/gateway/connection/tests.rs::above_the_limit_a_connection_is_refused_and_the_drain_says_goodbye_to_the_others`
  - `src/gateway/connection/tests.rs::the_accept_rate_refuses_a_burst`
  - `tests/gateway_amqp.rs::a_draining_node_closes_its_connections_with_320`

### UC-GTW-035

**Caso:** Um nome de fila que é um tópico válido fica como está, pontos viram sublinhados e qualquer outro é derivado (`naming` com hash); um exchange `E` vira o distribuidor `E-exchange`; o nome original fica na tag `amqp.name`, ou como `h:`+hash quando não cabe numa tag; filas nomeadas pelo servidor são `amq.gen-…` ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Nível:** U  
**Testes:**
  - `src/gateway/amqp/naming/tests.rs::a_valid_name_stays_dots_become_underscores_and_the_rest_is_derived`
  - `src/gateway/amqp/naming/tests.rs::the_original_name_fits_a_tag_or_becomes_its_hash`

### UC-GTW-036

**Caso:** Uma mensagem sem `content_type` publicada no exchange padrão é guardada como está (corpo exato, `amqp=none` no content type) e lida igual pela API nativa; qualquer outra vai no envelope `tabaAmqp`, que devolve propriedades, cabeçalhos tipados, exchange e routing key exatos; `x-death` é refeito a partir do motivo do dead-letter ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Nível:** U, I  
**Testes:**
  - `src/gateway/amqp/message/tests.rs::a_plain_message_of_the_default_exchange_is_stored_as_it_is`
  - `src/gateway/amqp/message/tests.rs::properties_headers_exchange_and_key_come_back_exactly`
  - `tests/gateway_amqp.rs::a_message_published_by_amqp_is_read_by_amqp_and_by_the_native_api`

### UC-GTW-037

**Caso:** Os argumentos da fila viram configurações do tópico (`x-message-ttl`, `x-expires`, `x-delivery-limit` N como `maxDeliveries` N+1, `x-dead-letter-exchange` para uma fila existente) ou são recusados com `406` nomeando o argumento; os tipos de exchange `direct`, `fanout`, `topic` e `headers` e seus bindings viram alvos do distribuidor; cada falha da API de cliente vira o reply code que o RabbitMQ mandaria ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Nível:** U  
**Testes:**
  - `src/gateway/amqp/resources/tests.rs::the_queue_arguments_translate_or_are_refused_naming_the_argument`
  - `src/gateway/amqp/resources/tests.rs::exchange_types_and_bindings_become_targets`
  - `src/gateway/amqp/tests.rs::a_failure_of_the_client_api_becomes_the_reply_code_rabbitmq_would_send`

### UC-GTW-038

**Caso:** A porta AMQP só abre com `gateway.amqp.enabled` ligado; uma mensagem publicada por AMQP é lida por AMQP e pela API nativa ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Nível:** I  
**Testes:**
  - `tests/gateway_amqp.rs::the_amqp_port_only_opens_with_the_key_on`
  - `tests/gateway_amqp.rs::a_message_published_by_amqp_is_read_by_amqp_and_by_the_native_api`

### UC-GTW-039

**Caso:** `taba gateway check-amqp <arquivo>` lê as definições que um RabbitMQ exportou e, com as mesmas regras do gateway, lista como erro o que ele recusaria (argumentos de fila, tipos de exchange, bindings para exchanges desconhecidas, fila de dead-letter não declarada, duas filas guardadas como o mesmo tópico, virtual host diferente de `/`) e como aviso o que funciona diferente (sem `x-delivery-limit`, `x-message-ttl` sem dead-letter, policies, ordem); sai com 1 quando há erro e 2 quando o arquivo não é de definições ([39-gateway.md](39-gateway.md#antes-de-migrar-check-amqp))  
**Nível:** U  
**Testes:**
  - `src/cli/tests.rs::gateway_check_amqp_takes_one_file`
  - `src/gateway/amqp/check/tests.rs::definitions_the_gateway_accepts_have_no_error`
  - `src/gateway/amqp/check/tests.rs::what_the_gateway_refuses_is_an_error_naming_the_resource`
  - `src/gateway/amqp/check/tests.rs::a_file_that_is_not_definitions_is_an_error_of_its_own`

### UC-GTW-040

**Caso:** As publicações de uma conexão AMQP que chegam juntas para um destino vão numa chamada de lote da API do cliente, com vários lotes em voo (até 1000 mensagens por conexão): cada uma recebe o seu confirm na ordem em que foi publicada; um método depois delas (um `basic.get`) vê todas as publicações anteriores; uma publicação num exchange que não existe fecha o canal com `404` depois de as anteriores serem confirmadas ([39-gateway.md](39-gateway.md#amqp-0-9-1))  
**Nível:** I  
**Testes:**
  - `tests/gateway_amqp.rs::the_publications_of_a_channel_are_in_flight_together_and_answered_in_order`

### UC-GTW-041

**Caso:** O formato do protocolo Kafka é lido e escrito: cada primitivo na codificação clássica e na compacta, os campos marcados (tagged fields) pulados, o cabeçalho do pedido com o client id (e as tags só numa versão flexível), um frame que espera o seu tamanho; uma entrada cortada ou malformada é um erro, nunca um panic, e nada é alocado antes de o tamanho ser conferido ([39-gateway.md](39-gateway.md#kafka))  
**Nível:** U  
**Testes:**
  - `src/gateway/kafka/codec/tests.rs::every_primitive_round_trips_in_both_encodings`
  - `src/gateway/kafka/codec/tests.rs::tagged_fields_are_skipped`
  - `src/gateway/kafka/codec/tests.rs::the_request_header_has_the_client_id_and_the_tags_only_when_flexible`
  - `src/gateway/kafka/codec/tests.rs::a_frame_waits_for_its_size_and_a_bad_size_is_an_error`
  - `src/gateway/kafka/codec/tests.rs::truncated_or_malformed_input_is_an_error_and_never_a_panic`

### UC-GTW-042

**Caso:** A porta Kafka só abre com `gateway.kafka.enabled`; o `ApiVersions` lista cada API com as versões que o gateway atende (uma versão desconhecida é respondida em v0 com `UNSUPPORTED_VERSION`, como o Kafka faz); o `Metadata` mostra os streams que o token alcança, e só eles, com um broker (id 0) no endereço anunciado, que é o líder de todas as partições ([39-gateway.md](39-gateway.md#kafka))  
**Nível:** I  
**Testes:**
  - `src/gateway/kafka/tests.rs::an_advertised_address_is_host_and_port`
  - `src/gateway/kafka/apis/tests.rs::api_versions_lists_every_api_and_answers_an_unknown_version_in_v0`
  - `src/gateway/kafka/apis/tests.rs::the_supported_versions_are_before_the_flexible_encoding`
  - `tests/gateway_kafka.rs::the_kafka_port_only_opens_with_the_gateway_on`
  - `tests/gateway_kafka.rs::the_metadata_shows_the_streams_with_one_broker`

### UC-GTW-043

**Caso:** Um `Produce` grava cada RecordBatch v2 como chegou (o offset base e a época do líder postos pelo primário) e responde o offset base; `acks=0` não recebe resposta; um produtor idempotente (`InitProducerId`) que manda um lote de novo o grava uma vez; os erros do Taba viram os códigos do Kafka (`UNKNOWN_TOPIC_OR_PARTITION`, `OUT_OF_ORDER_SEQUENCE_NUMBER`, `UNSUPPORTED_COMPRESSION_TYPE`, `NOT_LEADER_OR_FOLLOWER`...) ([39-gateway.md](39-gateway.md#kafka))  
**Nível:** I  
**Testes:**
  - `src/gateway/kafka/tests.rs::taba_errors_become_kafka_codes`
  - `tests/gateway_kafka.rs::a_batch_produced_is_fetched_back_as_written_and_listed_by_offset`
  - `tests/gateway_kafka.rs::an_idempotent_producer_writes_a_repeated_batch_once`

### UC-GTW-044

**Caso:** Um `Fetch` devolve os lotes de uma partição a partir de um offset como estão no disco, com o high watermark e o início do log, e espera até `max_wait_ms` quando não há nada; o `ListOffsets` dá o início (`-2`), o fim (`-1`) ou o primeiro registro no instante pedido ou depois dele ([39-gateway.md](39-gateway.md#kafka))  
**Nível:** I  
**Testes:**
  - `src/gateway/kafka/apis/tests.rs::list_offsets_by_time_finds_the_first_record_at_or_after_it`
  - `src/gateway/kafka/apis/tests.rs::a_timestamp_that_overflows_in_a_batch_does_not_panic_the_scan`
  - `tests/gateway_kafka.rs::a_batch_produced_is_fetched_back_as_written_and_listed_by_offset`

### UC-GTW-045

**Caso:** Consumidores Kafka dividem um grupo: o `FindCoordinator` responde o único broker, o `JoinGroup` faz de cada membro o líder de uma geração calculada dos membros e das partições, o `SyncGroup` dá a cada membro a parte do grupo do Taba (a mesma de um membro nativo), um heartbeat depois de uma mudança é `REBALANCE_IN_PROGRESS`, e o `LeaveGroup` tira o membro ([39-gateway.md](39-gateway.md#kafka))  
**Nível:** I  
**Testes:**
  - `src/gateway/kafka/tests.rs::the_generation_follows_the_members_and_the_partitions`
  - `src/gateway/kafka/tests.rs::a_subscription_gives_its_topics_and_the_assignment_is_the_taba_share`
  - `src/gateway/kafka/tests.rs::the_members_known_here_are_kept_per_group`
  - `tests/gateway_kafka.rs::kafka_members_share_a_group_and_commit_its_offsets`

### UC-GTW-046

**Caso:** O `OffsetCommit` grava o offset confirmado do grupo do Taba (o que `GET /topics/{topic}/partitions` mostra) e o `OffsetFetch` o lê de volta, para as partições pedidas ou, com uma lista nula, para cada partição em que o grupo tem um offset ([39-gateway.md](39-gateway.md#kafka))  
**Nível:** I  
**Testes:**
  - `tests/gateway_kafka.rs::kafka_members_share_a_group_and_commit_its_offsets`

### UC-GTW-047

**Caso:** Com a autenticação ligada, só `ApiVersions` e SASL são respondidos antes do `SaslAuthenticate`; o SASL/PLAIN toma o token do Taba como senha (o usuário é ignorado); um token ruim é `SASL_AUTHENTICATION_FAILED`, outro mecanismo é `UNSUPPORTED_SASL_MECHANISM`, e qualquer outra coisa antes fecha a conexão ([39-gateway.md](39-gateway.md#kafka))  
**Nível:** I  
**Testes:**
  - `src/gateway/kafka/apis/tests.rs::sasl_plain_takes_the_token_as_the_password`
  - `tests/gateway_kafka.rs::with_authentication_sasl_plain_carries_the_token`

### UC-GTW-048

**Caso:** O `CreateTopics` cria um stream (`retention.ms`, `retention.bytes` e `max.message.bytes` viram `ttl`, `maxBytes` e `maxMessageBytes`; um nome com pontos vira o tópico com `_` e guarda o nome na tag `kafka.name`), o `CreatePartitions` só o aumenta e o `DeleteTopics` remove um stream (nunca uma fila ou um distribuidor) ([39-gateway.md](39-gateway.md#kafka))  
**Nível:** I  
**Testes:**
  - `src/gateway/kafka/apis/tests.rs::a_kafka_topic_becomes_a_stream_with_the_configurations_taba_has`
  - `tests/gateway_kafka.rs::topics_are_created_grown_and_deleted_as_streams`

### UC-GTW-049

**Caso:** Uma fila declarada com `x-queue-type: stream` é um stream de uma partição (`x-max-age` e `x-max-length-bytes` viram `ttl` e `maxBytes`; uma não durável ou auto-delete, ou outro argumento, é `406`); os registros ficam depois de consumidos e confirmados, e o `basic.get` é recusado ([39-gateway.md](39-gateway.md#filas-do-tipo-stream))  
**Nível:** I  
**Testes:**
  - `src/gateway/amqp/resources/tests.rs::a_stream_queue_takes_the_retention_arguments_and_refuses_the_others`
  - `tests/gateway_amqp.rs::a_stream_queue_is_read_by_offset_with_the_prefetch_as_credit`

### UC-GTW-050

**Caso:** Um consumidor de uma fila stream começa onde o `x-stream-offset` diz (`first`, `last`, `next`, um offset, um instante ou um intervalo), recebe no máximo o prefetch sem confirmar, cada entrega com o seu `x-stream-offset`, e um ack devolve o crédito ([39-gateway.md](39-gateway.md#filas-do-tipo-stream))  
**Nível:** I  
**Testes:**
  - `src/gateway/amqp/connection/tests.rs::the_stream_offset_argument_says_where_a_consumer_starts`
  - `tests/gateway_amqp.rs::a_stream_queue_is_read_by_offset_with_the_prefetch_as_credit`

### UC-GTW-051

**Caso:** O gateway conta, por protocolo, as conexões que abre, fecha e recusa e as chamadas que faz à API do cliente, expostas como `taba.gateway.*` ([13-observabilidade.md](13-observabilidade.md#gateways))  
**Nível:** U  
**Testes:**
  - `src/gateway/stats/tests.rs::each_protocol_has_its_own_counters`
  - `src/gateway/stats/tests.rs::a_protocol_is_found_by_name`
  - `src/gateway/backend/tests.rs::a_call_is_counted_and_a_failure_is_counted_as_an_error`
  - `src/gateway/connection/tests.rs::the_connection_counters_follow_the_connections`
  - `tests/gateway_sqs.rs::the_metrics_count_the_requests_of_the_gateway_by_protocol`


### UC-GTW-052

**Caso:** Um exchange `x-delayed-message` roteia como o seu `x-delayed-type` (sem ele, `406`) e segura cada publicação pelo header `x-delay`, em milissegundos arredondados para cima em segundos, como o `delaySeconds` da publicação; sem `x-delay` a publicação é roteada na hora; o `check-amqp` aceita o exchange e confere os bindings pelo tipo de roteamento ([39-gateway.md](39-gateway.md#exchanges-e-bindings))  
**Nível:** I  
**Testes:**
  - `src/gateway/amqp/resources/tests.rs::a_delayed_exchange_routes_as_its_delayed_type_and_needs_one`
  - `src/gateway/amqp/resources/tests.rs::x_delay_becomes_whole_seconds_rounded_up_and_anything_else_is_no_delay`
  - `src/gateway/amqp/resources/tests.rs::a_delayed_publication_carries_its_delay_seconds_in_the_batch_item`
  - `src/gateway/amqp/check/tests.rs::a_delayed_exchange_with_its_type_passes_and_its_bindings_route_as_that_type`
  - `tests/gateway_amqp.rs::a_delayed_exchange_holds_each_publication_for_its_x_delay`

### UC-GTW-053

**Caso:** Um client Kafka produz um lote comprimido (qualquer codec do Kafka) e um fetch, um leitor nativo do stream e todo client leem os registros; o lote no disco não tem codec ([39-gateway.md](39-gateway.md#registros-e-erros))  
**Nível:** I  
**Testes:**
  - `tests/gateway_kafka.rs::a_compressed_batch_is_produced_and_fetched_back_without_compression`

### UC-GTW-054

**Caso:** O `ListGroups` lista os grupos com um offset confirmado ou um membro vivo, e o `DescribeGroups` descreve um como `Stable` com os membros e a parte de cada um (a que o `SyncGroup` dá), `Empty` depois que eles saíram e `Dead` quando nenhuma partição o conhece ([39-gateway.md](39-gateway.md#grupos-de-consumidores))  
**Nível:** U, I  
**Testes:**
  - `src/gateway/kafka/apis/tests.rs::the_groups_are_the_committed_and_the_live_ones_and_a_member_gets_its_share`
  - `src/gateway/kafka/apis/tests.rs::the_client_id_of_a_generated_member_id_is_what_comes_before_its_uuid`
  - `src/engine/log/tests.rs::the_live_members_of_each_group_are_the_ones_whose_lease_has_not_run_out`
  - `tests/gateway_kafka.rs::the_groups_are_listed_and_described_with_their_members_and_shares`

### UC-GTW-055

**Caso:** O `DescribeConfigs` descreve as seis configurações de um tópico a partir dos campos do stream (os padrões onde não há valor), e o `AlterConfigs` e o `IncrementalAlterConfigs` as mudam com um `PATCH` do stream; outro `cleanup.policy` é `INVALID_CONFIG` ([39-gateway.md](39-gateway.md#configurações-de-tópico))  
**Nível:** U, I  
**Testes:**
  - `src/gateway/kafka/apis/tests.rs::a_streams_fields_are_its_topic_configs_with_the_defaults_where_unset`
  - `src/gateway/kafka/apis/tests.rs::a_config_change_is_a_patch_of_the_stream_and_the_cleanup_policy_does_not_change`
  - `tests/gateway_kafka.rs::the_topic_configs_are_the_streams_fields_and_change_them`

### UC-GTW-056

**Caso:** O `OffsetForLeaderEpoch` responde a época de líder `0` e o fim confirmado de cada partição, e `UNKNOWN_TOPIC_OR_PARTITION` para um tópico que não existe ([39-gateway.md](39-gateway.md#o-que-o-gateway-kafka-suporta))  
**Nível:** I  
**Testes:**
  - `tests/gateway_kafka.rs::the_end_of_the_leader_epoch_is_the_end_of_the_partition`

### UC-GTW-057

**Caso:** Um grupo Kafka cujo tipo de protocolo não é `consumer` (o `connect` do Kafka Connect, o `sr` do Schema Registry) é liderado pelo primeiro membro: o líder recebe todos os membros com seus metadados, os seguidores recebem a distribuição que o líder enviou no seu `SyncGroup` (esperando por ela), um membro novo ou metadados mudados são uma nova geração, e um membro de uma geração anterior entra de novo ([39-gateway.md](39-gateway.md#grupos-de-consumidores))  
**Nível:** U, I  
**Testes:**
  - `src/engine/log/tests.rs::coordinated_groups::the_first_member_leads_sees_every_members_metadata_and_a_new_member_is_a_new_generation`
  - `src/engine/log/tests.rs::coordinated_groups::the_followers_get_the_part_the_leader_gave_them_and_an_old_generation_joins_again`
  - `src/engine/log/tests.rs::coordinated_groups::a_follower_waits_for_the_leaders_sync`
  - `src/engine/log/tests.rs::coordinated_groups::a_member_of_another_protocol_type_or_with_no_common_protocol_is_refused`
  - `tests/gateway_kafka.rs::a_group_of_another_protocol_type_is_led_by_a_member_that_assigns_the_others`

### UC-GTW-058

**Caso:** Direct reply-to pelo AMQP: um consumidor de `amq.rabbitmq.reply-to` com confirmação automática ganha uma fila da conexão, um pedido publicado com esse `reply_to` leva `amq.rabbitmq.reply-to.<fila>`, a resposta publicada no exchange padrão para esse nome chega a quem pediu com o correlation id, um consumidor de resposta com confirmação manual ou um pedido sem consumidor de resposta é `406`, e uma resposta depois de quem pediu sair é descartada ([39-gateway.md](39-gateway.md#direct-reply-to))  
**Nível:** I  
**Testes:**
  - `tests/gateway_amqp.rs::a_direct_reply_reaches_the_channel_that_asked_and_one_without_a_requester_is_dropped`

### UC-GTW-059

**Caso:** Um exchange redeclarado pelo AMQP com outros argumentos (outro `x-delayed-type`, por exemplo) é o mesmo exchange e fica com os primeiros, como no RabbitMQ, que só compara o tipo e as flags de um exchange; redeclarado com outra flag é `406` ([39-gateway.md](39-gateway.md#declarações))  
**Nível:** I  
**Testes:**
  - `tests/gateway_amqp.rs::an_exchange_redeclared_with_other_arguments_is_the_same_one_and_another_flag_is_refused`

### UC-GTW-060

**Caso:** Kafka: um commit de offset de uma geração que já acabou é recusado (`ILLEGAL_GENERATION`), também quando um membro saiu e voltou e os membros são os mesmos de antes (D381) ([39-gateway.md](39-gateway.md#grupos-de-consumidores))  
**Nível:** I  
**Testes:**
  - `tests/gateway_kafka.rs::a_commit_of_a_generation_that_is_over_is_refused_even_when_the_members_are_the_same_again`

### UC-GTW-061

**Caso:** Kafka: um grupo com assignor próprio (Kafka Streams) é liderado por um membro: cada membro recebe o que o líder atribuiu, não a divisão do Taba ([39-gateway.md](39-gateway.md#grupos-de-consumidores))  
**Nível:** I  
**Testes:**
  - `tests/gateway_kafka.rs::a_consumer_with_an_assignor_of_its_own_gets_what_its_leader_assigned`

### UC-GTW-062

**Caso:** Kafka: `InitProducerId` com um `transactional.id` precisa de um tempo acima de zero e até `transactions.timeout.max` (`INVALID_TRANSACTION_TIMEOUT`) ([39-gateway.md](39-gateway.md#transações-do-kafka))  
**Nível:** I  
**Testes:**
  - `tests/gateway_kafka.rs::a_transactional_producer_needs_a_timeout_within_the_limit`

### UC-GTW-063

**Caso:** AMQP: num canal com `tx.select`, o que ele publica e confirma só vale no `tx.commit`, tudo junto; `tx.rollback` descarta e as entregas podem ser confirmadas de novo; uma mensagem `mandatory` sem rota volta antes do `commit-ok`; o ack de uma mensagem cuja fila foi apagada não derruba o commit ([39-gateway.md](39-gateway.md#transações-do-amqp))  
**Nível:** I  
**Testes:**
  - `tests/gateway_amqp.rs::a_channel_with_tx_select_publishes_and_acknowledges_at_the_commit`
  - `tests/gateway_amqp.rs::an_acknowledged_message_whose_queue_was_deleted_does_not_fail_the_commit`

### UC-GTW-064

**Caso:** AMQP: uma transação acima de `transactions.max-operations` ou `transactions.max-bytes` fecha o canal com `406` na operação que passou; um canal é transacional ou tem confirms, nunca os dois, e `tx.commit` sem `tx.select` é `406` ([39-gateway.md](39-gateway.md#transações-do-amqp))  
**Nível:** I  
**Testes:**
  - `tests/gateway_amqp.rs::a_transaction_over_the_limits_closes_its_channel_at_the_operation_that_passed`
  - `tests/gateway_amqp.rs::a_channel_is_transactional_or_has_confirms`

### UC-GTW-065

**Caso:** Kafka: `ListTransactions` e `DescribeTransactions` mostram cada `transactional.id` que o token alcança com o estado, o produtor, o prazo e as partições dele, e `DescribeProducers` os produtores que uma partição lembra e onde começa a transação aberta de cada um ([39-gateway.md](39-gateway.md#transações-do-kafka))  
**Nível:** I  
**Testes:**
  - `tests/gateway_kafka.rs::an_open_transaction_is_listed_and_described_with_its_partitions_and_producer`
  - `tests/gateway_kafka.rs::the_producers_of_a_partition_are_described_with_where_they_are`
