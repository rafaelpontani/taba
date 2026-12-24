---
título: Roadmap
resumo: "O que falta fazer, em duas partes: o que tem data de lançamento e o que é vontade, ainda sem data. Cada item tem código, título, dificuldade e valor estimados de 0 a 10 e o objetivo em poucas linhas."
tipo: referência
status: parcial
verificado-em: 2026-12-23
fontes: [connectors/README.md, doc/pt-BR/30-decisoes.md]
---

# Roadmap

> Só o que **falta**. O que já foi feito e decidido está em [30-decisoes.md](30-decisoes.md), e o que cada versão trouxe em [54-novidades.md](54-novidades.md).
>
> - **Código:** `PRB-…` para um problema ou limite com proposta, `D…` para uma escolha de desenho ainda por fazer. Os documentos técnicos citam esses códigos, e um código nunca é reaproveitado.
> - **Dificuldade** (0 a 10): 2 são dias num módulo, 5 são uma a duas semanas com os testes de contrato, 8 são semanas no motor ou no cluster, 10 são meses e um subsistema novo.
> - **Valor** (0 a 10): o quanto o item pesa para quem usa ou contrata o Taba (10: sem ele a maioria não adota). As duas notas são estimativas e mudam com o que aprendermos.
> - Um item começa com um plano em `doc/plans/` na sua branch de trabalho. Quando termina, sai daqui no mesmo commit, e o que ele decidiu vai para o 30 e para o documento técnico.

## Ordem sugerida

Todos os itens sem data, do maior valor para o menor; no empate, o mais fácil primeiro. Um item que depende de outro vem logo depois dele (coluna "Depois de"). É uma sugestão: a ordem real é decidida quando um item ganha data.

| # | Código | Item | Área | Valor | Dificuldade | Depois de |
|---|---|---|---|---|---|---|
| 1 | D354 | Retry atrasado com TTL e dead-letter (AMQP) | Gateways | 8 | 6 |  |
| 2 | PRB-087 | Consumo em três nós no dobro do RabbitMQ | Desempenho | 8 | 7 |  |
| 3 | PRB-123 | Frameworks AMQP na suíte de contrato | Gateways | 7 | 4 |  |
| 4 | PRB-170 | Chart Helm validado num cluster de verdade | Operação e infraestrutura como código | 7 | 4 |  |
| 5 | PRB-150 | Operações de stream em todos os conectores | Streams | 7 | 5 |  |
| 6 | PRB-082 | `consume` e `ack` sem fila atrás das publicações | Desempenho | 7 | 6 |  |
| 7 | PRB-156 | Latência de stream em três nós pelo Kafka | Streams | 7 | 6 |  |
| 8 | PRB-171 | Validar contra MinIO e AWS S3 | Backup em S3 | 6 | 3 |  |
| 9 | PRB-166 | Política de versão nos caminhos da API | Conectores e contrato da API | 6 | 3 |  |
| 10 | PRB-172 | Benchmark publicado, em um e em três nós | Desempenho | 6 | 4 |  |
| 11 | PRB-056 | Lápide e revogação num `outbox` durável | Backup em S3 | 6 | 5 |  |
| 12 | PRB-086 | Custo de memória por mensagem | Desempenho | 6 | 6 |  |
| 13 | D356 | Prioridade das mensagens (AMQP) | Gateways | 6 | 7 |  |
| 14 | D362 | Gateway MQTT 3.1.1 e 5.0 | Gateways | 6 | 8 |  |
| 15 | PRB-162 | Mensagens no status dos gateways | Observabilidade e API | 5 | 3 |  |
| 16 | PRB-079 | Conector PHP no Packagist | Conectores e contrato da API | 5 | 3 |  |
| 17 | PRB-183 | `taba-cli` no winget, no Scoop e no Homebrew | Operação e infraestrutura como código | 5 | 3 |  |
| 18 | PRB-138 | Estatísticas próprias de stream | Streams | 5 | 4 |  |
| 19 | PRB-182 | Repositórios apt e yum do `taba-cli` | Operação e infraestrutura como código | 5 | 4 |  |
| 20 | D360 | Vários virtual hosts (AMQP) | Gateways | 5 | 5 |  |
| 21 | D359 | Limite de tamanho da fila (AMQP) | Gateways | 5 | 5 |  |
| 22 | PRB-152 | Não liderar abaixo do fim do bucket | Streams | 5 | 5 |  |
| 23 | PRB-053 | Snapshot periódico do diário | Backup em S3 | 5 | 5 |  |
| 24 | PRB-055 | Restauração paralela por tópico | Backup em S3 | 5 | 5 |  |
| 25 | PRB-168 | Forma `async` do conector Rust | Conectores e contrato da API | 5 | 5 |  |
| 26 | PRB-173 | Benchmark de regressão no CI | Testes, CI e segurança | 5 | 5 |  |
| 27 | PRB-178 | Posse estrita também nos streams de dados | Streams | 5 | 5 |  |
| 28 | PRB-143 | Versões flexíveis e sessões de fetch (Kafka) | Gateways | 5 | 6 |  |
| 29 | PRB-180 | Transações v2 do Kafka (KIP-890) | Gateways | 5 | 6 | PRB-143 |
| 30 | D353 | Share groups, KIP-932 (Kafka) | Gateways | 5 | 8 | PRB-143 |
| 31 | PRB-145 | `DescribeCluster` e `DeleteRecords` (Kafka) | Gateways | 5 | 5 | PRB-143 |
| 32 | PRB-144 | Heartbeat Kafka por qualquer nó | Gateways | 5 | 6 |  |
| 33 | PRB-063 | Deduplicação da FIFO na liberação | Cluster e entrega | 5 | 6 |  |
| 34 | PRB-064 | Partida a frio mais segura | Cluster e entrega | 5 | 6 |  |
| 35 | D358 | Consumidor ativo único (AMQP) | Gateways | 5 | 7 |  |
| 36 | PRB-083 | Chamadas entre nós em protobuf | Desempenho | 5 | 7 |  |
| 37 | PRB-136 | Primário novo liderando enquanto copia | Streams | 5 | 7 |  |
| 38 | PRB-112 | Capacidade do volume no Kubernetes | Operação e infraestrutura como código | 4 | 2 |  |
| 39 | PRB-117 | Trocar o certificado do AMQPS sem reiniciar | Gateways | 4 | 3 |  |
| 40 | PRB-121 | Calibrar os tetos do gateway AMQP | Gateways | 4 | 3 |  |
| 41 | PRB-025 | `diskBytes` sem consulta por leitura | Desempenho | 4 | 3 |  |
| 42 | PRB-066 | Grupos separados que se juntam sozinhos | Cluster e entrega | 4 | 3 |  |
| 43 | PRB-050 | Mais variáveis `OTEL_*` | Observabilidade e API | 4 | 3 |  |
| 44 | PRB-109 | Administração de tokens em todos os conectores | Conectores e contrato da API | 4 | 3 |  |
| 45 | PRB-167 | Fixtures da suíte de conformidade | Conectores e contrato da API | 4 | 3 |  |
| 46 | PRB-081 | Repetição segura com `ECONNRESET` | Conectores e contrato da API | 4 | 3 |  |
| 47 | PRB-175 | Verificação da documentação por idioma no CI | Documentação | 4 | 3 |  |
| 48 | PRB-181 | `atomic=true` num distribuidor | Conectores e contrato da API | 4 | 3 |  |
| 49 | PRB-184 | Binários de Windows e macOS assinados | Operação e infraestrutura como código | 4 | 3 |  |
| 50 | PRB-155 | Modo stream no driver OMB | Streams | 4 | 4 |  |
| 51 | PRB-131 | Limite de banda da cópia de um nó que entra | Streams | 4 | 4 |  |
| 52 | D352 | SASL/SCRAM, OAUTHBEARER e mTLS (Kafka) | Gateways | 4 | 5 |  |
| 53 | D349.1 | Guardar comprimido o lote Kafka | Gateways | 4 | 5 |  |
| 54 | PRB-137 | Fetch entre nós em binário | Streams | 4 | 5 |  |
| 55 | PRB-151 | Leitura do bucket por `Range` | Streams | 4 | 5 |  |
| 56 | PRB-057, PRB-065 | Índice de ids por segmento | Backup em S3 | 4 | 5 |  |
| 57 | PRB-147 | Produzir num distribuidor pelo Kafka | Gateways | 4 | 6 |  |
| 58 | PRB-148 | Sessão de stream para consumidores AMQP | Gateways | 4 | 6 |  |
| 59 | PRB-179 | Backup consistente das transações | Backup em S3 | 4 | 7 |  |
| 60 | PRB-120 | Entregas AMQP como uso de fila volátil | Gateways | 3 | 2 |  |
| 61 | PRB-071 | Permissão de cada rota no OpenAPI | Observabilidade e API | 3 | 2 |  |
| 62 | D224 | Provider no Pulumi Registry | Operação e infraestrutura como código | 3 | 2 |  |
| 63 | PRB-115 | Entregas AMQP no limite de taxa | Gateways | 3 | 3 |  |
| 64 | PRB-039 | Listar os ids de um bloco sem varrer o tópico | Desempenho | 3 | 3 |  |
| 65 | PRB-091 | Benchmark sem saturar o host | Desempenho | 3 | 3 |  |
| 66 | PRB-130 | Medir a volta de um nó com o disco vazio | Streams | 3 | 3 |  |
| 67 | PRB-139 | Limpar streams apagados com o nó fora | Streams | 3 | 3 |  |
| 68 | PRB-101 | Renovação da invisibilidade no PHP | Conectores e contrato da API | 3 | 3 |  |
| 69 | D223 | SDK Java do provider Pulumi | Operação e infraestrutura como código | 3 | 3 |  |
| 70 | PRB-176 | Integração do conector C# no CI | Testes, CI e segurança | 3 | 3 |  |
| 71 | PRB-146 | Commit Kafka sem encerrar concessões nativas | Gateways | 3 | 4 |  |
| 72 | PRB-093 | Mensagens atrasadas contadas à parte | Desempenho | 3 | 4 |  |
| 73 | PRB-135 | Equilíbrio dos primários com poucas partições | Streams | 3 | 4 |  |
| 74 | PRB-024 | Taxas por grupo | Cluster e entrega | 3 | 4 |  |
| 75 | PRB-102 | Timeout da chamada inteira no Ruby | Conectores e contrato da API | 3 | 4 |  |
| 76 | PRB-110 | Provas do provider Pulumi | Operação e infraestrutura como código | 3 | 4 |  |
| 77 | PRB-019 | Rebaixar e reconferir sem varrer o tópico | Desempenho | 3 | 5 |  |
| 78 | PRB-149 | Compactar também no bucket | Streams | 3 | 5 |  |
| 79 | PRB-054 | Recuperar antes os segmentos de um ex-primário | Backup em S3 | 3 | 5 |  |
| 80 | PRB-080 | `asyncio` do Python sem threads | Conectores e contrato da API | 3 | 5 |  |
| 81 | PRB-174 | Gerador dos catálogos | Documentação | 3 | 5 |  |
| 82 | D361 | Shovel e federation (AMQP) | Gateways | 3 | 9 |  |
| 83 | PRB-169 | Exemplos na tabela dos conectores | Conectores e contrato da API | 2 | 1 |  |
| 84 | PRB-073 | Tirar a exceção do `cargo audit` | Testes, CI e segurança | 2 | 1 |  |
| 85 | PRB-125 | VitePress sem `overrides` | Documentação | 2 | 1 |  |
| 86 | PRB-157 | Início da fase medida do benchmark | Streams | 2 | 2 |  |
| 87 | PRB-072 | Esquemas do backup e dos `signals` no OpenAPI | Observabilidade e API | 2 | 2 |  |
| 88 | PRB-154 | Drivers de contrato sem espera fixa | Testes, CI e segurança | 2 | 2 |  |
| 89 | PRB-124 | Casos de uso dos tutoriais | Documentação | 2 | 2 |  |
| 90 | PRB-061 | Lembrar os nós que saíram por drain | Cluster e entrega | 2 | 3 |  |
| 91 | PRB-177 | Outras línguas na documentação | Documentação | 2 | 6 |  |

## Com data de lançamento

_Nada com data por enquanto._ Um item vem para cá quando ganha uma versão e uma data, e sai de "Sem data".

## Sem data

O que queremos fazer e ainda não tem data, por área. Dentro de cada área, a ordem é a do valor.

### Gateways

#### D354 — Retry atrasado com TTL e dead-letter (AMQP)

**Dificuldade:** 6/10 · **Valor:** 8/10

Atender o padrão clássico de retry do RabbitMQ: `x-message-ttl` abaixo de 60 s, o `expiration` por mensagem e a mensagem vencida indo para a fila de dead-letter, em vez de ser apagada. Exige mover a mensagem de verdade para o destino (`deadLetterTarget`, `deadLetterOnExpiry`), porque o alias de dead-letter de hoje só lê.

#### PRB-123 — Frameworks AMQP na suíte de contrato

**Dificuldade:** 4/10 · **Valor:** 7/10

Provar que o Spring AMQP, o MassTransit e o Celery funcionam sobre o gateway: `frameworks/amqp/` em `connectors/gateway-contract-broker`, com um teste curto por framework, rodado no RabbitMQ e no Taba.

#### D356 — Prioridade das mensagens (AMQP)

**Dificuldade:** 7/10 · **Valor:** 6/10

`x-max-priority` com até 32 níveis: em cada dono, o índice de entrega ordenado por prioridade e depois por idade. Cada dono entrega primeiro a sua mensagem de maior prioridade, não a do cluster. Não vale para FIFO.

#### D362 — Gateway MQTT 3.1.1 e 5.0

**Dificuldade:** 8/10 · **Valor:** 6/10

Um gateway MQTT sobre a mesma base do AMQP (D250): sessões, QoS 0 e 1, mensagens retidas e curingas sobre distribuidores.

#### PRB-145 — `DescribeCluster` e `DeleteRecords` (Kafka)

**Dificuldade:** 5/10 · **Valor:** 5/10

Fechar as APIs de administração que faltam. `DescribeCluster` só existe em versões flexíveis (depende do PRB-143). `DeleteRecords` pede um offset inicial lógico no motor, acima do primeiro segmento guardado.

#### PRB-143 — Versões flexíveis e sessões de fetch (Kafka)

**Dificuldade:** 6/10 · **Valor:** 5/10

A codificação flexível (KIP-482) em toda API atendida e as sessões de fetch (KIP-227). É pré-requisito do PRB-145 e do D353, e protege contra clientes que larguem as versões antigas.

#### D360 — Vários virtual hosts (AMQP)

**Dificuldade:** 5/10 · **Valor:** 5/10

Um vhost vira um prefixo dos nomes dos tópicos (`<vhost>.`, com a regra dos [nomes](39-gateway.md#nomes)), e um token só alcança os vhosts que os seus prefixos permitem. O vhost `/` continua sem prefixo.

#### D359 — Limite de tamanho da fila (AMQP)

**Dificuldade:** 5/10 · **Valor:** 5/10

Atender `x-max-length`, `x-max-length-bytes` e `x-overflow`, conferindo a contagem da fila na publicação: `reject-publish` recusa com `basic.nack`, e `drop-head` remove a mais antiga. Num cluster a contagem é aproximada, e essa tolerância fica escrita.

#### D358 — Consumidor ativo único (AMQP)

**Dificuldade:** 7/10 · **Valor:** 5/10

Uma concessão por fila no cluster: um consumidor recebe, os outros esperam e assumem quando ele sai. Falta definir como isso combina com uma fila espalhada por vários donos.

#### D353 — Share groups, KIP-932 (Kafka)

**Dificuldade:** 8/10 · **Valor:** 5/10

`ShareGroupHeartbeat`, `ShareFetch` e `ShareAcknowledge` sobre um stream, com uma trava de aquisição por offset e a contagem de tentativas. Vem depois do PRB-143.

#### PRB-144 — Heartbeat Kafka por qualquer nó

**Dificuldade:** 6/10 · **Valor:** 5/10

Hoje um heartbeat que chega por outro nó é um rebalanceamento. O objetivo é guardar os membros Kafka no grupo do motor de streams (no primário da partição 0), para qualquer nó responder.

#### PRB-180 — Transações v2 do Kafka (KIP-890)

**Dificuldade:** 6/10 · **Valor:** 5/10

Anunciar o `transaction.version` 2 e atender o `AddPartitionsToTxn` v4, o `EndTxn` v5 e o `Produce` v12, em que o servidor acrescenta a partição sozinho e cada transação tem a sua época. Hoje os clients usam o protocolo anterior, que o coordenador atende por inteiro. Precisa das versões flexíveis do `Produce` e do `Fetch` (PRB-143).

#### D352 — SASL/SCRAM, OAUTHBEARER e mTLS (Kafka)

**Dificuldade:** 5/10 · **Valor:** 4/10

SCRAM-SHA-256/512, com as chaves derivadas do token quando ele é criado (só tokens novos), e mTLS ligando um certificado a um token. O OAUTHBEARER espera o OIDC, hoje fora do escopo.

#### D349.1 — Guardar comprimido o lote Kafka

**Dificuldade:** 5/10 · **Valor:** 4/10

Guardar o lote comprimido e descomprimir só para a API JSON e para a compactação. Só faz sentido se o OMB com `compression.type=lz4` e `zstd` mostrar que o disco pesa mais que a CPU (D349).

#### PRB-147 — Produzir num distribuidor pelo Kafka

**Dificuldade:** 6/10 · **Valor:** 4/10

Mostrar ao client Kafka um distribuidor cujos alvos são todos streams como um tópico com as partições de um alvo, e mandar cada lote a todos os alvos (D303).

#### PRB-148 — Sessão de stream para consumidores AMQP

**Dificuldade:** 6/10 · **Valor:** 4/10

Hoje cada consumidor AMQP de uma fila stream é um leitor próprio da API de cliente. O objetivo é uma sessão do motor de stream com entrega empurrada, como a das filas, e os registros contados no `queue.declare-ok`.

#### PRB-117 — Trocar o certificado do AMQPS sem reiniciar

**Dificuldade:** 3/10 · **Valor:** 4/10

Observar os arquivos do certificado e trocar o acceptor quando eles mudam. Hoje o certificado só é lido na partida.

#### PRB-121 — Calibrar os tetos do gateway AMQP

**Dificuldade:** 3/10 · **Valor:** 4/10

Medir com o sistema `taba-amqp` do benchmark e ajustar os padrões de `gateway.amqp.*`, que hoje são valores iniciais.

#### PRB-115 — Entregas AMQP no limite de taxa

**Dificuldade:** 3/10 · **Valor:** 3/10

Contar cada entrega empurrada (`basic.consume`) no balde do token, com o crédito esperando fichas.

#### PRB-120 — Entregas AMQP como uso de fila volátil

**Dificuldade:** 2/10 · **Valor:** 3/10

Fazer o núcleo de stream tocar a fila volátil a cada retirada, para que um consumidor AMQP conte como uso dela.

#### PRB-146 — Commit Kafka sem encerrar concessões nativas

**Dificuldade:** 4/10 · **Valor:** 3/10

Uma rota de commit do motor que move o offset confirmado sem encerrar as concessões dos membros nativos do mesmo grupo.

#### D361 — Shovel e federation (AMQP)

**Dificuldade:** 9/10 · **Valor:** 3/10

Decidido junto com a multi-região, que está fora do escopo. Até lá, um consumidor que republica em outro cluster faz o mesmo papel.

### Desempenho

A meta é o dobro da vazão dos brokers da mesma classe (RabbitMQ, NATS) na mesma máquina, com o Kafka só como referência (D195), medida com o `bench/run.sh` ([38-benchmarks.md](38-benchmarks.md)) antes e depois de cada item.

#### PRB-087 — Consumo em três nós no dobro do RabbitMQ

**Dificuldade:** 7/10 · **Valor:** 8/10

Em três nós o Taba consome 1,8 vez o RabbitMQ; a meta é 2 vezes (num nó já chega). Perfilar a CPU por mensagem, baratear a entrega (escolher, aplicar e contar um `GET` numa só tomada do tópico) e depois medir `backlog-1kb` e `failover-1kb`.

#### PRB-082 — `consume` e `ack` sem fila atrás das publicações

**Dificuldade:** 6/10 · **Valor:** 7/10

Num nó saturado, o consumo espera atrás das publicações. Medir, uma de cada vez: um `ack` de várias mensagens numa requisição, a publicação em lote e a precedência do `consume`/`ack` quando o nó satura.

#### PRB-086 — Custo de memória por mensagem

**Dificuldade:** 6/10 · **Valor:** 6/10

Uma mensagem de 1 KB custa de 900 a 1 060 bytes além do corpo, e o `memory.limit` só conta o corpo. Encolher o registro em memória (o id compartilhado, os campos raros fora do registro quente) e fazer o `memory.limit` contar o custo inteiro.

#### PRB-172 — Benchmark publicado, em um e em três nós

**Dificuldade:** 4/10 · **Valor:** 6/10

Uma rodada `standard` do `bench/run.sh` publicada em [38-benchmarks.md](38-benchmarks.md), com a medição do cluster de três nós contra os outros brokers.

#### PRB-083 — Chamadas entre nós em protobuf

**Dificuldade:** 7/10 · **Valor:** 5/10

Passar a protobuf as chamadas entre nós que ainda são JSON (repasse, listas de sincronização, recuperação e restauração, rotas de controle, o canal), como decidido na D186: primeiro as listas, por último o canal.

#### PRB-025 — `diskBytes` sem consulta por leitura

**Dificuldade:** 3/10 · **Valor:** 4/10

Manter em memória a soma dos corpos de cada tópico, atualizada na escrita e na remoção, em vez de uma consulta por tópico a cada leitura de `/metrics/topics*`. Depois, `taba.storage.disk.usage`.

#### PRB-019 — Rebaixar e reconferir sem varrer o tópico

**Dificuldade:** 5/10 · **Valor:** 3/10

Uma estrutura ordenada com posição para que rebaixar a mensagem do meio e reconferir as prontas quando o `maxDeliveries` muda não varram a memória do tópico com a trava presa.

#### PRB-039 — Listar os ids de um bloco sem varrer o tópico

**Dificuldade:** 3/10 · **Valor:** 3/10

Um índice por posição em memória, para a listagem de ids de um bloco não varrer o mapa do tópico inteiro a cada trecho.

#### PRB-093 — Mensagens atrasadas contadas à parte

**Dificuldade:** 4/10 · **Valor:** 3/10

Contar as mensagens atrasadas à parte no índice e nas estatísticas (como o `ApproximateNumberOfMessagesDelayed` do SQS), para não pesarem na entrega justa nem sumirem de `visibleMessages`. Quando uma carga real publicar muitas delas.

#### PRB-091 — Benchmark sem saturar o host

**Dificuldade:** 3/10 · **Valor:** 3/10

Deixar núcleos para o host no plano do `bench/run.sh` (no máximo os núcleos físicos menos um, ou um aviso) e achar a rajada de escritas por volta de 140 s (suspeito: o checkpoint do WAL).

### Streams

#### PRB-150 — Operações de stream em todos os conectores

**Dificuldade:** 5/10 · **Valor:** 7/10

Leitura por offset, grupos, `cleanupPolicy`, `localTtl`, `localMaxBytes` e tombstone pelo nome nos conectores Java, Node.js, Python, Go, PHP e Ruby, no Terraform e no Pulumi, sobre `connectors/contract/scenarios/stream.scn`.

#### PRB-156 — Latência de stream em três nós pelo Kafka

**Dificuldade:** 6/10 · **Valor:** 7/10

O p50 em três nós pelo gateway Kafka é de 121 ms, contra 10 ms do Kafka, a 10 000 msg/s, com causa não identificada. Medir com `bench/profile.sh` num cluster, com três rodadas, antes de mudar algo.

#### PRB-136 — Primário novo liderando enquanto copia

**Dificuldade:** 7/10 · **Valor:** 5/10

Hoje um primário novo copia antes de liderar, e as escritas das suas partições esperam (a D290 previa o dono anterior liderando até o novo alcançar). Decidir pelo benchmark de uma entrada sob carga: um passo "líder até ficar pronto" no anel, ou uma cópia rápida (PRB-130, PRB-131).

#### PRB-152 — Não liderar abaixo do fim do bucket

**Dificuldade:** 5/10 · **Valor:** 5/10

Guardar no cluster o fim de cada partição no bucket e recusar liderar abaixo dele enquanto o S3 não responder, para uma partição escrita de novo depois de perdidas todas as cópias não ficar atrás do backup.

#### PRB-138 — Estatísticas próprias de stream

**Dificuldade:** 4/10 · **Valor:** 5/10

`/stats/topics` e as métricas de tópico mostrarem os contadores do stream (fim, confirmado, atraso dos grupos), e uma resposta própria na rota de grupos, em vez de tratar o stream como um distribuidor.

#### PRB-178 — Posse estrita também nos streams de dados

**Dificuldade:** 5/10 · **Valor:** 5/10

Uma partição do coordenador só é liderada depois que todo membro diz onde a cópia dele termina (D384); uma partição de um stream de dados fica com a mais longa das que responderam, e com um nó fora de alcance essa pode não ser a que tem os últimos registros confirmados. Decidir quando vale esperar (custa disponibilidade) e oferecer isso, por stream ou numa chave.

#### PRB-155 — Modo stream no driver OMB

**Dificuldade:** 4/10 · **Valor:** 4/10

O modo stream no driver de `connectors/omb`, para comparar o Taba com o Kafka pela API nativa e não só pelo gateway.

#### PRB-131 — Limite de banda da cópia de um nó que entra

**Dificuldade:** 4/10 · **Valor:** 4/10

Um limite de cópia (`stream.replica.catch-up.*`), medido com o benchmark, para a cópia de um nó que entra não disputar disco e rede com os clientes.

#### PRB-137 — Fetch entre nós em binário

**Dificuldade:** 5/10 · **Valor:** 4/10

Trocar o JSON com base64 do fetch entre nós por um corpo binário com os lotes como estão em disco.

#### PRB-151 — Leitura do bucket por `Range`

**Dificuldade:** 5/10 · **Valor:** 4/10

Ler do bucket só o trecho pedido (`Range` com um pequeno índice por objeto), ou um cache com o tamanho na configuração, em vez de baixar o objeto inteiro e guardar só os quatro últimos.

#### PRB-130 — Medir a volta de um nó com o disco vazio

**Dificuldade:** 3/10 · **Valor:** 3/10

Um teste medido, com um log de 1 GB, do que trafega entre os nós quando um nó volta sem disco e copia todas as suas partições de uma vez.

#### PRB-135 — Equilíbrio dos primários com poucas partições

**Dificuldade:** 4/10 · **Valor:** 3/10

Medir no benchmark se um nó que lidera mais partições que os outros vira gargalo e, se virar, rever a escolha dos primários.

#### PRB-139 — Limpar streams apagados com o nó fora

**Dificuldade:** 3/10 · **Valor:** 3/10

Apagar na partida as pastas de um stream removido enquanto o nó estava fora, com um teste de partida a frio em `tests/stream_cluster.rs`.

#### PRB-149 — Compactar também no bucket

**Dificuldade:** 5/10 · **Valor:** 3/10

Reescrever os objetos antigos do bucket a partir dos segmentos compactados, para um stream compactado não guardar todas as versões no S3.

#### PRB-157 — Início da fase medida do benchmark

**Dificuldade:** 2/10 · **Valor:** 2/10

Descobrir por que o `bench_wait_measure_start` (`bench/lib.sh`) às vezes não acha o marcador e deixa `raw/<célula>.t0` vazio.

### Backup em S3

#### PRB-056 — Lápide e revogação num `outbox` durável

**Dificuldade:** 5/10 · **Valor:** 6/10

Gravar a lápide e a revogação num `outbox` durável, para que uma definição removida com o gestor fora do ar não volte numa restauração.

#### PRB-171 — Validar contra MinIO e AWS S3

**Dificuldade:** 3/10 · **Valor:** 6/10

Rodar o backup e a restauração contra um MinIO e um AWS S3 reais (hoje só o SeaweedFS é validado) e medir a latência de publicação com e sem S3.

#### PRB-053 — Snapshot periódico do diário

**Dificuldade:** 5/10 · **Valor:** 5/10

Compactar o diário de cada tópico com um *snapshot* periódico, para a restauração não reler o histórico inteiro.

#### PRB-055 — Restauração paralela por tópico

**Dificuldade:** 5/10 · **Valor:** 5/10

Restaurar os tópicos em paralelo, filtrando pelo anel já na leitura, para reduzir o tempo de volta de um cluster.

#### PRB-057, PRB-065 — Índice de ids por segmento

**Dificuldade:** 5/10 · **Valor:** 4/10

Um índice leve de ids por segmento no bucket, para a busca depois de uma exclusão por morte e a varredura na partida não lerem todo o bucket do tópico.

#### PRB-179 — Backup consistente das transações

**Dificuldade:** 7/10 · **Valor:** 4/10

Depois de uma perda total, cada fila e cada stream volta ao último ponto que o bucket tem dele, então uma transação pode voltar com uma parte e sem a outra. Gravar no bucket um ponto que todos os tópicos de uma transação alcançaram, e restaurar até ele.

#### PRB-054 — Recuperar antes os segmentos de um ex-primário

**Dificuldade:** 5/10 · **Valor:** 3/10

Calcular a vida dos segmentos de um primário que deixou de sê-lo pelos rodapés e diários, para recuperá-los antes do `ttl`.

### Cluster e entrega

#### PRB-063 — Deduplicação da FIFO na liberação

**Dificuldade:** 6/10 · **Valor:** 5/10

Fechar as brechas da deduplicação FIFO durante a restauração e a troca de primário ([07-cluster.md](07-cluster.md), seção 10.9): ampliar a janela enquanto o cluster restaura, reconstruir a lista provisória num primário novo e reter as publicações FIFO até a primeira consulta responder.

#### PRB-064 — Partida a frio mais segura

**Dificuldade:** 6/10 · **Valor:** 5/10

Resolver os casos da partida a frio ([07-cluster.md](07-cluster.md), seção 10.5): o desempate quando dois nós partem sozinhos, conferir o `last_seen` antes de recuar o log de excluídos e guardar as lápides por mais tempo que a ausência esperada de um nó.

#### PRB-066 — Grupos separados que se juntam sozinhos

**Dificuldade:** 3/10 · **Valor:** 4/10

Continuar sondando os IPs antigos num intervalo maior depois de `cluster.restore.probe.timeout`, para dois grupos que se encontram mais tarde se juntarem sozinhos ([07-cluster.md](07-cluster.md), seção 10.11).

#### PRB-024 — Taxas por grupo

**Dificuldade:** 4/10 · **Valor:** 3/10

`publishRate`, `consumeRate` e `ackRate` em `GroupStats`, com uma janela só para os `stats.topics.top-groups` maiores grupos de cada tópico (D92).

#### PRB-061 — Lembrar os nós que saíram por drain

**Dificuldade:** 3/10 · **Valor:** 2/10

Guardar no banco do nó (ou derivar da lista de parada e dos batimentos do S3) os nós que saíram por drain, para a API continuar a mostrá-los depois de um reinício.

### Observabilidade e API

#### PRB-162 — Mensagens no status dos gateways

**Dificuldade:** 3/10 · **Valor:** 5/10

Contar as mensagens onde o gancho de cada protocolo for barato e acrescentar `messagesIn`/`messagesOut` ao `GET /nodes/{nodeId}/gateways`.

#### PRB-050 — Mais variáveis `OTEL_*`

**Dificuldade:** 3/10 · **Valor:** 4/10

Ler `OTEL_EXPORTER_OTLP_TIMEOUT`, `OTEL_EXPORTER_OTLP_COMPRESSION` e as variáveis por sinal, e pôr `trace_id` e `span_id` no log JSON quando o span for amostrado.

#### PRB-071 — Permissão de cada rota no OpenAPI

**Dificuldade:** 2/10 · **Valor:** 3/10

Uma extensão `x-required-permission` em cada operação, com um teste que a confira com o `need()` de `http/auth`.

#### PRB-072 — Esquemas do backup e dos `signals` no OpenAPI

**Dificuldade:** 2/10 · **Valor:** 2/10

Uma `struct` (ou um gêmeo em `http/openapi/schemas.rs`) para os relatórios do backup em S3 e os `signals` do status de um nó, que hoje são `object` sem campos.

### Conectores e contrato da API

#### PRB-166 — Política de versão nos caminhos da API

**Dificuldade:** 3/10 · **Valor:** 6/10

Decidir se a API ganha um prefixo de versão (`/v1`) e como uma versão nova convive com a antiga, antes de mais conectores fixarem os caminhos.

#### PRB-168 — Forma `async` do conector Rust

**Dificuldade:** 5/10 · **Valor:** 5/10

A *feature* `async` (`tokio`) do `taba-client`, com as nove operações e o `subscribe` (D135), e a versão mínima do Rust fechada no protótipo (1.70 é uma estimativa, D68).

#### PRB-079 — Conector PHP no Packagist

**Dificuldade:** 3/10 · **Valor:** 5/10

Publicar `taba/client` no Packagist por um repositório espelho somente leitura, com o `composer.json` na raiz, feito por `git subtree split` a cada Release (D70.1, D70.2). Criar o espelho e o pacote é do dono; até lá os arquivos vão anexados à Release (D70.3). Uma versão publicada não pode ser apagada.

#### PRB-109 — Administração de tokens em todos os conectores

**Dificuldade:** 3/10 · **Valor:** 4/10

As cinco chamadas de `/tokens` em todos os conectores (hoje só o Go as tem) e um cenário de contrato com a autenticação ligada.

#### PRB-167 — Fixtures da suíte de conformidade

**Dificuldade:** 3/10 · **Valor:** 4/10

Pares requisição/resposta e documentos de teste do leitor de JSON, ao lado dos cenários de `connectors/contract/` (D183), para cada conector conferir o formato sem um nó.

#### PRB-081 — Repetição segura com `ECONNRESET`

**Dificuldade:** 3/10 · **Valor:** 4/10

Medir com que frequência o Node.js e o Python repetem uma publicação já aplicada depois de um `ECONNRESET`; se importar, `Connection: close` nas publicações sem `deduplicationId`, ou repetir só verbos idempotentes.

#### PRB-181 — `atomic=true` num distribuidor

**Dificuldade:** 3/10 · **Valor:** 4/10

Uma publicação num distribuidor escreve em cada fila separadamente, e uma delas pode falhar (`status` por destino). Com `?atomic=true` ela seria uma transação de uma só publicação: todas as filas a recebem ou nenhuma.

#### PRB-080 — `asyncio` do Python sem threads

**Dificuldade:** 5/10 · **Valor:** 3/10

Medir o cliente `asyncio` com muitos long pollings concorrentes; se as threads de trabalho pesarem, um HTTP/1.1 próprio sobre os *streams* do `asyncio`.

#### PRB-101 — Renovação da invisibilidade no PHP

**Dificuldade:** 3/10 · **Valor:** 3/10

Uma renovação opcional por `pcntl_alarm` com `pcntl_async_signals` (PHP 7.1+, não no Windows) enquanto um handler roda.

#### PRB-102 — Timeout da chamada inteira no Ruby

**Dificuldade:** 4/10 · **Valor:** 3/10

Um HTTP/1.1 próprio sobre `TCPSocket`, como o do conector Rust, para o `request_timeout` limitar a chamada inteira e não cada espera.

#### PRB-169 — Exemplos na tabela dos conectores

**Dificuldade:** 1/10 · **Valor:** 2/10

Um link para o exemplo de cada linguagem na tabela de `connectors/README.md`, como o C# já tem.

### Operação e infraestrutura como código

#### PRB-170 — Chart Helm validado num cluster de verdade

**Dificuldade:** 4/10 · **Valor:** 7/10

Validar o chart ([34-chart-helm.md](34-chart-helm.md)) num Kubernetes gerenciado, e não só no kind: sondas, parada com drain e o `Service` interno da porta do cluster.

#### PRB-183 — `taba-cli` no winget, no Scoop e no Homebrew

**Dificuldade:** 3/10 · **Valor:** 5/10

Um manifesto por versão para cada um, escrito pela release a partir do `SHA256SUMS`: um pull request para `microsoft/winget-pkgs`, um bucket do Scoop e um tap do Homebrew. O `upgrade` passa a deixar também com eles o que eles instalaram.

#### PRB-182 — Repositórios apt e yum do `taba-cli`

**Dificuldade:** 4/10 · **Valor:** 5/10

Publicar o `.deb` e o `.rpm` que cada versão já tem ([D392](30-decisoes.md)) num repositório assinado, para que `apt upgrade` e `dnf upgrade` atualizem o programa: um repositório próprio no GitHub Pages, uma chave GPG para os pacotes, e só versões finais.

#### PRB-112 — Capacidade do volume no Kubernetes

**Dificuldade:** 2/10 · **Valor:** 4/10

Uma chave com a capacidade do volume (por exemplo `storage.capacity`), que o chart preencha com o `sizeLimit`, porque com `emptyDir` o nó mede o disco da máquina.

#### PRB-184 — Binários de Windows e macOS assinados

**Dificuldade:** 3/10 · **Valor:** 4/10

Um certificado de editor para o binário de Windows (SmartScreen) e a notarização do de macOS (Gatekeeper), para que um arquivo baixado pelo navegador abra sem aviso.

#### PRB-110 — Provas do provider Pulumi

**Dificuldade:** 4/10 · **Valor:** 3/10

Um programa mínimo em .NET e em Go em `examples/`, um passo no `verify` que instale os pacotes publicados e rode `pulumi preview`, e os cenários num executor que o `uc_coverage` leia (UC-IAC-025, 026, 030 a 034).

#### D223 — SDK Java do provider Pulumi

**Dificuldade:** 3/10 · **Valor:** 3/10

No primeiro pedido: `java` no `generate.sh` e no `package.sh`, um job de publicação no Maven Central (a conta já existe, D242) e a configuração em [27-ci-cd.md](27-ci-cd.md#provider-pulumi).

#### D224 — Provider no Pulumi Registry

**Dificuldade:** 2/10 · **Valor:** 3/10

Depois da primeira versão final conferida: `docs/_index.md` e `docs/installation-configuration.md` no espelho e o pull request para o `pulumi/registry`.

### Testes, CI e segurança

#### PRB-173 — Benchmark de regressão no CI

**Dificuldade:** 5/10 · **Valor:** 5/10

Um benchmark curto e estável no CI que acuse uma queda de vazão ou de latência antes de um merge.

#### PRB-176 — Integração do conector C# no CI

**Dificuldade:** 3/10 · **Valor:** 3/10

Rodar `connectors/csharp/scripts/integration.sh` no CI, como já rodam os testes de contrato e o `validate.sh` (D365).

#### PRB-154 — Drivers de contrato sem espera fixa

**Dificuldade:** 2/10 · **Valor:** 2/10

No cenário `kafka/reference/transactions.scn`, o leitor de uma transação aberta espera 4 s para mostrar que nada mais chega: ler no lugar o fim estável da partição, quando todo driver souber pedi-lo. Nos drivers de contrato AMQP em Go e C#, trocar a espera de 50 ms depois de um erro do broker pelo aviso de fechamento da biblioteca ([KI-046](36f-problemas-conhecidos.md#ki-046-testes-que-ainda-dependiam-de-tempo)).

#### PRB-073 — Tirar a exceção do `cargo audit`

**Dificuldade:** 1/10 · **Valor:** 2/10

Quando o `aws-sigv4` depender de `crypto-bigint` >= 0.7.6: `cargo update -p aws-sigv4` e apagar o `RUSTSEC-2026-0387` de `.cargo/audit.toml`.

### Documentação

#### PRB-175 — Verificação da documentação por idioma no CI

**Dificuldade:** 3/10 · **Valor:** 4/10

Rodar o `verificar.mjs` em cada pasta de idioma (hoje só lê `doc/pt-BR/`) e pôr os dois verificadores num job de pull request ([27-ci-cd.md](27-ci-cd.md)).

#### PRB-174 — Gerador dos catálogos

**Dificuldade:** 5/10 · **Valor:** 3/10

Um gerador que leia os cartões e as linhas `/// UC:` e regenere os catálogos de casos de uso (26a/26b) nas duas línguas, em vez de mantê-los à mão.

#### PRB-124 — Casos de uso dos tutoriais

**Dificuldade:** 2/10 · **Valor:** 2/10

Um cartão por tutorial (47 a 51), numa área nova, citado por uma linha do `connectors/examples/run.sh`, com o `uc_coverage` lendo os `.sh` de `connectors/examples/`.

#### PRB-125 — VitePress sem `overrides`

**Dificuldade:** 1/10 · **Valor:** 2/10

Tirar o `overrides` que força o Vite 6.4.6 quando sair um VitePress 2 final, e conferir no navegador o build, a troca de idioma e as abas de código.

#### PRB-177 — Outras línguas na documentação

**Dificuldade:** 6/10 · **Valor:** 2/10

Novas pastas de idioma ao lado de `doc/pt-BR/` e `doc/en-US/`, seguindo a regra de que toda mudança vale para todas ([24-convencoes.md](24-convencoes.md#documentação-em-vários-idiomas)).

## Fora do escopo (por enquanto)

Interface gráfica de administração; autenticação avançada (OAuth/OIDC, política por operação); processamento de streams (ler o histórico de novo é o que um tópico stream faz, [53-streams.md](53-streams.md), D287 a D309, D321 a D330); **multi-região** (e com ela shovel e federation, D361); os conectores **C** e **C++** (D68.4; as versões-base, C89 com `libcurl` 7.34 e C++03, são confirmadas quando forem retomados); o **ID estável entre vidas** e a **escrita em disco no commit**, descartados na retomada do cluster (D176): o primeiro traria de volta o nó desatualizado que reaparece, e o segundo custaria uma escrita em disco por confirmação, quando o backup em S3 já cobre a queda total. Itens fora do escopo podem ser reavaliados.

## Fontes e provas

- `doc/08c-proximos-passos.md` (os passos da 0.1 e o "depois"), `doc/08b-pendencias.md` (as pendências por marco), `connectors/README.md` (o estado dos conectores), `21-pipeline-ci-cd.md` e `.github/` (o que falta no CI).
- O que está aberto foi conferido contra o repositório (código, workflows, manifestos) e contra execuções reais descritas em [23-operacao.md](23-operacao.md).
