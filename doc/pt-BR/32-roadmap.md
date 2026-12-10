---
título: Roadmap
resumo: O que já está pronto (a versão 0.1) e o que vem a seguir, em marcos — versionamento do contrato de cliente, demais conectores, publicação, Kubernetes, operação, desempenho, os recursos mais usados do RabbitMQ e do Kafka — e as tarefas abertas de cada área, cada uma com o seu código.
tipo: referência
status: parcial
verificado-em: 2026-12-10
fontes: [connectors/README.md, doc/pt-BR/30-decisoes.md]
---

# Roadmap

> Este é o **plano de próximos passos**, só com o que está **aberto** (o feito está resumido em "Onde estamos"). Cada tarefa tem um código (`PRB-…` para um problema ou limite com proposta, `D…` para uma escolha de desenho ainda por fazer), que os documentos técnicos citam; o que já foi decidido está em [30-decisoes.md](30-decisoes.md). Regra do projeto: uma tarefa concluída sai daqui no mesmo commit, e o que ela decidiu vai para o 30 e para o documento técnico; um limite que fica é escrito no documento técnico da funcionalidade. O código nunca é reaproveitado.

## Onde estamos: a versão 0.1

A **0.1 fecha** quando uma pessoa sobe um cluster de três nós com um comando, usa a API pelo `taba-cli` num terminal e por um aplicativo de console em C#. Os cinco primeiros passos a fecharam (um sexto, o contrato OpenAPI, veio depois); todos estão **feitos**:

| Passo | Estado |
|---|---|
| 1 — `taba-cli`, o primeiro conector (comandos, perfis, TUI, imagem Docker, binários para 6 plataformas) | ✅ |
| 2 — Docker e Compose (`Dockerfile`, `docker-compose.yml` de três nós, HAProxy de exemplo, `taba init`) | ✅ |
| 3 — Conector C# (nove operações, `subscribe`, injeção de dependência, testes unitários e de integração) | ✅ |
| 4 — Exemplo de console em C# (`examples/csharp-console/`) | ✅ |
| 5 — Validação de ponta a ponta (`docker/validate.sh`: cluster, `taba-cli`, queda e volta de nós, sem perda de mensagem) | ✅ |
| 6 — Contrato OpenAPI (APIs de cliente e de monitoramento), gerado das rotas, servido por cada nó com uma interface em `/docs` e publicado em `openapi/` | ✅ |

Também está pronto o **servidor** inteiro (nó, cluster, FIFO, volátil, distribuidor, tokens, mTLS, observabilidade) e o **CI/CD** com versionamento automático ([27-ci-cd.md](27-ci-cd.md)).

> ⚠️ **Ressalvas** (achadas ao documentar): perder **dois nós seguidos** trava o cluster (a exclusão forçada do marco 4 é a saída); o `scope=cluster` das métricas de tópico da API de operação não agrega entre nós (a agregação do marco 4).

## Marcos

A ordem é uma **proposta**; os marcos 1 e 2 não dependem um do outro.

### Marco 1 — Contrato da API de cliente

| Item | Detalhe | Fecha |
|---|---|---|
| **Política de versionamento nos caminhos** ⬜ | Os documentos OpenAPI existem ([15](15-api-visao-geral.md)); falta decidir a política do prefixo (hoje não há `/v1`) **antes** de os outros conectores fixarem os caminhos | RF-22 |
| **Suíte de conformidade** 🟡 | `connectors/contract/` ✅: os cenários (`core.scn` e os entre linguagens), os drivers dos oito conectores e um Taba de um nó no Docker ([21-conectores.md](21-conectores.md#os-testes-de-contrato), D183). Faltam ⬜: as fixtures (pares requisição/resposta) e os documentos de teste do leitor de JSON | UC-CNT (nível `K`) |

### Marco 2 — Os demais conectores

Em fases ([21-conectores.md](21-conectores.md)); as fases 2, 3 e 4 **não dependem entre si**, só da 1:

| Fase | Linguagens | Observação |
|---|---|---|
| 1 — Referência | **Python** (a mais legível) e **Java** (a base mais antiga) ✅ | Estressam o desenho nas duas pontas. Prontos (D68.2) com os testes de contrato (D183); publicados no PyPI (D230) e no Maven Central (D242) |
| 2 — Núcleo C | **C** (`libtaba`) e **C++** (cabeçalho C++03 sobre a `libtaba`) ⏸ | Adiado, sem data (D68.4); veja "Fora do escopo (por enquanto)" |
| 3 — Plataformas | **Node.js** ✅ e **Go** ✅ | Node.js pronto (D68.2); Go pronto (D68.3) |
| 4 — Restantes | **PHP** ✅ e **Ruby** ✅; no **Rust**, a forma `async` | PHP e Ruby prontos (D68.3); falta a publicação (PRB-079) |
| 5 — Integração | Os cenários passam em **todos** contra o Taba real ✅ (`connectors/contract/run.sh`, D183); exemplos de uso preenchem a tabela do README ⬜ | Depende do marco 1 |

Ao retomar a fase 2: confirmar as versões-base que a regra de [21-conectores.md](21-conectores.md) dá para o C (C89 com `libcurl` 7.34) e o C++ (C++03), e fechar no protótipo a do Rust `async` (1.70 é uma estimativa) (D68).

### Marco 3 — Publicação

| Item | Detalhe |
|---|---|
| Pacotes 🟡 (PRB-079) | nuget.org (`Taba.*`), crates.io (`taba-client`, `taba-cli`) npm (`taba-client`, D229), PyPI (`taba-client`, D230) e RubyGems (`taba-client`, D232) automatizados no `release.yml` por Trusted Publishing, o Maven Central (`io.github.rafaelpontani:taba-client`, D242) por um token e uma assinatura GPG, e o módulo Go por uma tag `connectors/go/vX.Y.Z` (D231), ligados pelas variáveis `PUBLISH_CRATES`, `NUGET_USER`, `CONNECTOR_NPM`, `CONNECTOR_PYPI`, `CONNECTOR_RUBYGEMS`, `CONNECTOR_MAVEN` e `CONNECTOR_GO` ([27-ci-cd.md](27-ci-cd.md#publicação-e-metadados)); falta o Packagist (PHP, `taba/client`): um repositório espelho somente leitura com o `composer.json` na raiz, feito por `git subtree split` a cada Release, e o pacote com a versão da Release, como os outros (D70.1, D70.2); criar o espelho e o pacote é do dono; enquanto isso os arquivos são anexados à Release (D70.3). **Não podem ser apagados** |
| Imagens ✅ | Docker Hub e GHCR, com o mesmo digest em todas as tags ([27-ci-cd.md](27-ci-cd.md#tags-docker-e-tags-flutuantes)) |
| Repositório público ⬜ | Hoje privado; a publicação definitiva é uma decisão do dono |

### Marco 4 — Operação em produção

| Item | Detalhe | Fecha |
|---|---|---|
| **Kubernetes** 🟡 | Chart Helm pronto e testado em kind ([34-chart-helm.md](34-chart-helm.md)); falta a validação em um cluster de verdade (sondas, parada com drain, `Service` interno da porta do cluster) e publicar o chart | RNF-10 |
| **Exclusão forçada** ⬜ | Perder dois nós seguidos trava o cluster (`quorum-lost`): sobra um nó, a exclusão do segundo não se efetiva e os reiniciados não reentram. Rota manual de exclusão para destravar (hoje a saída é reiniciar tudo; a retomada do cluster restaura o que estava em disco), ou tabela por época; ver "Evolução futura" do protocolo de cluster | C |
| **ID estável entre vidas** ⬜ | Reaproveitar o ID de um nó que volta para ressincronizar só o delta, sem trazer de volta o nó desatualizado (D176) | Retomada do cluster |
| **Escrita em disco no commit** ⬜ | Gravar em disco ao confirmar, para preservar também o que estava só em memória numa queda total (D176) | Retomada do cluster |
| **Backup e restauração** 🟡 | ✅ Feito: backup opcional em S3 (segmentos, diário, definições, batimento, restauração, evicção, flush, parada do cluster; [33-backup-s3.md](33-backup-s3.md)). ⬜ Falta: compactar o diário com um *snapshot* periódico por tópico (PRB-053), recuperar mais cedo os segmentos de um primário que deixou de sê-lo, calculando a vida pelos rodapés e diários (PRB-054), restaurar por tópico em paralelo, filtrando pelo anel na leitura (PRB-055), gravar a lápide e a revogação num `outbox` durável para não ressuscitar definições removidas com o gestor fora do ar (PRB-056), um índice leve de ids por segmento para a busca depois de uma exclusão por morte e para a varredura na partida, que hoje leem todo o bucket do tópico (PRB-057, PRB-065), validar contra um MinIO/AWS reais (o teste de hoje usa um S3 de mentira em HTTP) e medir a latência de publicação com e sem S3 | Descoberta J |
| **Agregação entre nós das métricas de tópico** ⬜ | O `/stats/topics…` da API de cliente já junta o cluster (D156), mas o `/metrics/topics*` da API de operação com `scope=cluster` ainda é a visão de um nó; e os percentis de latência e o maior grupo do consolidado são o máximo dos nós. A rota interna e o `fan-out`, com os histogramas e as listas de grupos entre os nós | A, PRB-059 |
| **Benchmarks** 🟡 | ✅ Feito: o script comparativo local `bench/run.sh` (OMB em Docker contra Kafka, Redpanda, RabbitMQ e NATS JetStream; [38-benchmarks.md](38-benchmarks.md)). ⬜ Falta: uma rodada `standard` publicada, a medição do cluster de três nós e o benchmark de regressão no CI | RNF-02 |

### Marco 5 — Desempenho e custo por mensagem

A meta é o dobro da vazão dos brokers da mesma classe (RabbitMQ, NATS) na mesma máquina, com o Kafka só como referência (D195); medido com `bench/run.sh` ([38-benchmarks.md](38-benchmarks.md)). Cada item é medido antes e depois:

| Código | Tarefa |
|---|---|
| **PRB-087** | Em três nós o Taba consome 1,8 vez o RabbitMQ (meta: 2 vezes; em um nó já chega). Perfilar a CPU por mensagem num nó de um cluster; baratear a entrega (escolher, aplicar e contar um `GET` numa só tomada do tópico; o log de mensagens excluídas sem índice aleatório por linha); depois os workloads `backlog-1kb` e `failover-1kb` contra o RabbitMQ, e o NATS numa máquina cujo disco faça um fsync barato |
| **PRB-082** | Num nó saturado, o `consume` e o `ack` esperam atrás das publicações (cada mensagem custa três requisições HTTP, um `ack` por mensagem). Medir, uma por vez: um `ack` de várias mensagens numa requisição (aditivo), a publicação em lote, e a precedência do `consume`/`ack` sobre as publicações quando o nó satura (`bench/run.sh --systems taba --workloads simple-1kb`) |
| **PRB-086** | Uma mensagem de 1 KB custa de 900 a 1 060 bytes além do corpo (`tests/memory_cost.rs`), e o `memory.limit` conta só o corpo. Uma cópia só do id compartilhada pelos mapas, o tipo de conteúdo internado, os campos pouco usados do `MessageMeta` fora do registro quente, um mapa com as folhas mais cheias; o `memory.limit` contar o custo inteiro; rodar de novo o perfil `consume` (backlog de um milhão de mensagens) |
| **PRB-083** | As chamadas entre nós que não são operações sobre mensagens ainda são JSON (repasse de chamadas, listas de sincronização, recuperação e restauração em NDJSON com base64, rotas de controle, o canal). Passá-las a protobuf (decidido, D186), primeiro as listas, por último o canal |
| **PRB-091** | Numa máquina pequena, três nós na taxa máxima levam o host ao limite e a máquina virtual do Docker para por um segundo. Deixar núcleos para o host no plano do `bench/run.sh` (no máximo os núcleos físicos menos um, ou um aviso); achar a rajada de escritas por volta de 140 s (suspeito: o checkpoint do WAL do banco do tópico) |
| **PRB-019** | Rebaixar a mensagem do meio (`nth(len/2)`) e conferir as prontas quando o `maxDeliveries` muda varrem a memória do tópico, com a trava presa: uma estrutura ordenada com posição |
| **PRB-025** | `diskBytes` soma os corpos com uma consulta por tópico a cada leitura de `/metrics/topics*` (e a cada raspagem no modo `by-tags` e `per-topic`): a soma em memória por tópico, atualizada na escrita e na remoção; depois `taba.storage.disk.usage` |
| **PRB-039** | A listagem de ids de um bloco varre o mapa em memória do tópico inteiro a cada trecho: um índice por posição em memória |
| **PRB-093** | Uma mensagem atrasada conta como em processamento até ser liberada (pesa na entrega justa e some de `visibleMessages`): contá-la à parte no índice e nas estatísticas, como o `ApproximateNumberOfMessagesDelayed` do SQS, quando uma carga real publicar muitas atrasadas |

### Marco 6 — Documentação e repositório

| Item | Detalhe |
|---|---|
| **Idioma da raiz** ✅ | `README.md` e `AGENTS.md` em **en-US**, apontando para `doc/README.md` (que lista a documentação de cada idioma) |
| **`uc_coverage` lendo os catálogos novos** ✅ | Lê os cartões de `26a`/`26b` |
| **Gerador dos catálogos** ⬜ (E) | Os catálogos de casos de uso (26a/26b) e as decisões (30) são mantidos à mão, e o placar só muda quando alguém o atualiza: um gerador que leia os cartões e as linhas `/// UC:` e regenere os dois catálogos nas duas línguas |
| **Casos de uso dos tutoriais** ⬜ (PRB-124) | Os programas dos tutoriais 47 a 51 rodam contra um nó, mas nenhum cartão os descreve: um cartão por tutorial, numa área nova, citado por uma linha do `connectors/examples/run.sh`, com o `uc_coverage` lendo os `.sh` de `connectors/examples/` |
| **VitePress sem `overrides`** ⬜ (PRB-125) | O site força o Vite 6.4.6 sob o VitePress 1.6.4 (o Vite 5 tem avisos abertos): tirar o `overrides` quando sair um VitePress 2 final e conferir no navegador o build, a troca de idioma e as abas de código |
| **Diagramas desta documentação** ✅ | Os 31 pontos estão desenhados (índice em [24-convencoes.md](24-convencoes.md#índice-dos-diagramas)); a fonte é o JSON do Archify |
| **Verificação automática** ⬜ (F) | O `verificar.mjs` só conhece `doc/pt-BR/` (rotas, chaves e códigos citados só no texto en-US não são conferidos): rodá-lo por idioma e pôr os dois verificadores num job de PR ([27-ci-cd.md](27-ci-cd.md)) |
| **Job de integração no CI** 🟡 | Os testes de contrato dos conectores rodam no `ci.yml` em todo pull request para `release` ✅; `connectors/csharp/scripts/integration.sh` e `validate.sh` continuam só à mão ⬜ |
| **Traduções** 🟡 | ✅ `doc/en-US/` espelha `doc/pt-BR/`. ⬜ Outras pastas de idioma ao lado delas; toda mudança vale para todas ([24-convencoes.md](24-convencoes.md#documentação-em-vários-idiomas)) |

### Marco 7 — Tópicos do tipo stream

O tipo stream ([53-streams.md](53-streams.md), D287 a D309). As fases 1 a 5 estão feitas no servidor ✅: o log das partições em disco, publicação e leitura por offset num nó e por um distribuidor, réplica por fetch com o quórum, o anel (entradas, drain, reinício) e os grupos de consumidores. As fases 6 a 9 estão feitas ✅: os conectores Rust e C# e as ferramentas, o gateway Kafka ([39-gateway.md](39-gateway.md#kafka), D321 a D325) e as filas stream do RabbitMQ ([39-gateway.md](39-gateway.md#filas-do-tipo-stream), D326). O que falta, em ordem:

| Fase | Detalhe | Fecha |
|---|---|---|
| 6 — Conectores e ferramentas ✅ | Conectores Rust e C# (D294), `taba-cli`, Terraform, Pulumi, o chart Helm e o `validate.sh` | — |
| 7 — Gateway Kafka ✅ | O protocolo do Kafka numa porta do nó, com o contrato de seis linguagens rodado contra o Kafka 3.9 e 4.1 e contra o Taba; produzir num distribuidor continua aberto (D303, PRB-147) | — |
| 8 — Streams do RabbitMQ ✅ | `x-queue-type: stream` no gateway AMQP (D302, D326), com o `streams.scn` no contrato das seis linguagens | PRB-148 |
| 9 — Backup em S3 e camadas ✅ | Os streams no backup, o armazenamento em camadas e a compactação por chave (D327 a D330) | PRB-149, PRB-150, PRB-151, PRB-152 |
| 10 — Benchmark final 🟡 | ✅ O OMB contra o gateway Kafka e contra o Kafka, com um e três nós ([38-benchmarks.md](38-benchmarks.md)). ⬜ O driver OMB do Taba em modo stream e as operações de stream nos outros seis conectores | PRB-131, PRB-135, PRB-136, PRB-137, PRB-155 |

### Marco 8 — Os recursos mais usados do RabbitMQ e do Kafka

O que uma aplicação escrita para o RabbitMQ ou o Kafka mais usa e os gateways ainda recusam ou não atendem ([39-gateway.md](39-gateway.md#diferenças-do-rabbitmq), [39-gateway.md](39-gateway.md#diferenças-do-kafka)), a partir de um levantamento de 2026-12-08 (RabbitMQ 4.3/4.4, Kafka 4.2). Não há pesquisa pública com o uso de cada recurso, então o **valor** é um julgamento a partir do que os frameworks e as ferramentas comuns pedem por padrão: **0 a 10** para quem usa ou contrata o Taba (10: sem ele a maioria das aplicações daquele protocolo não migra). A **dificuldade** é uma primeira estimativa: **baixa** (dias, um módulo), **média** (uma a duas semanas, alguns módulos e os testes de contrato), **alta** (semanas, o motor ou o cluster) ou **muito alta** (meses, um subsistema novo). Cada item vira um plano em `doc/plans/` na sua branch de trabalho antes de começar; a coluna "Código" é o identificador do item, e o que ainda está em aberto em cada um está [abaixo da tabela](#em-aberto-nos-itens-do-marco-8).

| # | Item | Protocolo | Dificuldade | Valor | Plano | Código |
|---|---|---|---|---|---|---|
| 1 | **Exchange `x-delayed-message`** ⬜ | AMQP | Baixa | 7 | O header `x-delay` (ms) vira o `delaySeconds` da publicação ([12-entrega.md](12-entrega.md#publicação-com-atraso)), arredondado para cima; a exchange é um distribuidor com o tipo de `x-delayed-type`; o `check-amqp` para de recusá-la; um cenário em `reference/` e `taba/` nos seis drivers | D355 |
| 2 | **Compressão dos lotes** ⬜ | Kafka | Média | 9 | Descomprimir gzip, snappy, lz4 e zstd no `Produce`, conferir e gravar os registros sem compressão (o formato em disco não muda, D291); depois, guardar o lote comprimido e descomprimir só para a API JSON e a compactação; o OMB com `compression.type=lz4` e `zstd` | D349 (D307) |
| 3 | **APIs de administração de grupos e configurações** ⬜ | Kafka | Média | 8 | `ListGroups`, `DescribeGroups`, `DescribeConfigs` e `OffsetForLeaderEpoch` a partir do que `partitions` e o tópico já têm; depois `DeleteRecords`, `AlterConfigs` e `DescribeCluster`; `kafka-consumer-groups.sh`, Kafka UI e um exportador de lag no contrato | PRB-145 |
| 4 | **Retry atrasado com TTL e dead-letter** ⬜ | AMQP | Média | 8 | `x-message-ttl` abaixo de 60 s e o `expiration` por mensagem; uma mensagem expirada vai para a fila de dead-letter (`x-dead-letter-exchange` na expiração) em vez de ser apagada; o padrão clássico da "fila de espera" como cenário | D354 |
| 5 | **Kafka Connect e Schema Registry sobre o Taba** ⬜ | Kafka | Média | 7 | Um teste de contrato que roda o Kafka Connect (modo distribuído, tópicos internos compactados) e um schema registry (Confluent, Karapace ou Apicurio) contra o gateway; corrigir o que eles pedem, começando pelo item 3 | D351 |
| 6 | **Direct reply-to** ⬜ | AMQP | Média | 6 | `amq.rabbitmq.reply-to` como uma fila volátil da conexão, alcançada de qualquer nó; uma resposta a uma conexão que fechou é descartada, como no RabbitMQ; cenários de RPC do MassTransit, NServiceBus e Celery | D357 |
| 7 | **Vários virtual hosts** ⬜ | AMQP | Média | 5 | Um vhost vira um prefixo dos nomes dos tópicos (`<vhost>.` com a regra dos [nomes](39-gateway.md#nomes)), e um token só alcança os vhosts que seus prefixos permitem; `/` continua sem prefixo | D360 |
| 8 | **Limite de tamanho da fila** (`x-max-length`, `x-max-length-bytes`, `x-overflow`) ⬜ | AMQP | Média | 5 | A contagem da fila (aproximada num cluster) conferida na publicação: `reject-publish` recusa (`basic.nack`), `drop-head` remove a mais antiga; a tolerância da contagem escrita | D359 |
| 9 | **SASL/SCRAM, OAUTHBEARER e mTLS** ⬜ | Kafka | Média | 4 | SCRAM-SHA-256/512 com chaves derivadas do token quando ele é criado (só tokens novos); mTLS ligando um certificado a um token; OAUTHBEARER junto com o OIDC (hoje fora do escopo) | D352 |
| 10 | **Versões flexíveis e sessões de fetch** ⬜ | Kafka | Média | 5 | A codificação flexível (KIP-482) em toda API atendida e as sessões de fetch (KIP-227); pré-requisito do item 12 e proteção contra clientes que larguem as versões antigas | PRB-143 |
| 11 | **Consumidor ativo único** ⬜ | AMQP | Alta | 5 | Uma concessão por fila no cluster: um consumidor recebe, os outros esperam e assumem quando ele sai | D358 |
| 12 | **Share groups (KIP-932)** ⬜ | Kafka | Alta | 5 | `ShareGroupHeartbeat`, `ShareFetch` e `ShareAcknowledge` sobre um stream, com uma trava de aquisição por offset e a contagem de tentativas; depois do item 10 | D353 |
| 13 | **Prioridade das mensagens** ⬜ | AMQP | Alta | 6 | `x-max-priority` até 32 níveis (como as quorum queues do RabbitMQ 4.3): o índice de entrega ordenado por prioridade e depois por idade, em cada dono; não em FIFO | D356 |
| 14 | **MQTT 3.1.1 e 5.0** ⬜ | MQTT | Alta | 6 | Um gateway sobre a base do AMQP (D250): sessões, QoS 0 e 1, mensagens retidas, curingas sobre distribuidores | D362 |
| 15 | **Transações e exactly-once** ⬜ | Kafka | Muito alta | 7 | Coordenador de transações, lotes de controle, `read_committed`, commit de offset transacional; Kafka Streams `exactly_once_v2`, Flink e Debezium no contrato | D350 (D295) |
| 16 | **Shovel e federation** | AMQP | Muito alta | 3 | Depende de multi-região (fora do escopo, abaixo) | D361 |

Ordem sugerida: 1, 2, 3 e 4 primeiro (o maior valor por esforço: o retry atrasado do RabbitMQ, que a maioria das aplicações usa, e o que trava uma aplicação Kafka ou quem a opera no primeiro dia), depois de 5 a 10, depois os itens que mudam o motor (11 a 15).

#### Em aberto nos itens do marco 8

- **1 (D355):** o plugin atrasa o roteamento e o Taba atrasa a entrega, então um binding feito durante a espera não é alcançado; um destino FIFO recusa o atraso.
- **2 (D349):** primeiro descomprimir no `Produce` (`flate2`, `snap`, `lz4_flex` e um decodificador de zstd), gastando CPU e disco; guardar o lote comprimido só se o disco pesar mais que a CPU na medição do OMB.
- **4 (D354):** um `deadLetterOnExpiry` novo do tópico, ligado por padrão só nas filas declaradas pelo AMQP; em aberto o custo da varredura de expiração com TTLs curtos.
- **5 (D351):** depende do item 3 (o Connect lê a configuração dos seus tópicos internos com `DescribeConfigs`).
- **6 (D357):** o nome da fila codifica o nó e a conexão, para que uma resposta publicada em qualquer nó chegue nela.
- **9 (D352):** SCRAM só para tokens criados depois (as chaves derivam do token na criação); OAUTHBEARER espera o OIDC.
- **11 (D358):** como uma concessão por fila combina com a entrega de uma fila espalhada por vários donos.
- **12 (D353):** as APIs de share só existem em versões flexíveis (item 10).
- **13 (D356):** cada dono entrega primeiro a sua mensagem de maior prioridade, não a do cluster (a mesma aproximação da ordem de uma fila).
- **15 (D350):** um plano só para ele; os produtores transacionais costumam comprimir (item 2).
- **16 (D361):** decidido junto com a multi-região; até lá, um consumidor que republica em outro cluster faz o mesmo.

## Tarefas abertas por área

O que não está num marco. Cada limite que a tarefa resolveria já está descrito no documento técnico da funcionalidade.

### Cluster e entrega

| Código | Tarefa |
|---|---|
| **PRB-061** | Um nó que saiu por drain só é listado e endereçável enquanto o nó que recebe se lembra dele (até 64, em memória): guardá-los no banco do nó, ou derivá-los da lista de parada e dos batimentos do S3, para poder devolvê-lo pela API depois de um reinício |
| **PRB-063** | Deduplicação da FIFO na liberação ([07-cluster.md](07-cluster.md), seção 10.9): (a) ampliar `fifo.dedup.window` enquanto o cluster restaura, ou restaurar as vidas antes do fim da janela; (b) reconstruir a lista provisória a partir das mensagens acima da marca d'água quando um novo primário assume o grupo; (c) reter as publicações FIFO até a primeira consulta responder |
| **PRB-064** | Partida a frio ([07-cluster.md](07-cluster.md), seção 10.5): (a) o desempate do reencontro de grupos quando dois nós partem sozinhos; (b) conferir o `last_seen` das vidas dos nós presentes antes de recuar a data do log de excluídos; (c) guardar as lápides por mais tempo que a ausência esperada de um nó |
| **PRB-066** | Sondagem dos IPs antigos ([07-cluster.md](07-cluster.md), seção 10.11): continuar sondando num intervalo maior depois de `cluster.restore.probe.timeout`, para dois grupos que se encontram depois se juntarem sozinhos |
| **PRB-024** | Taxas por grupo (`publishRate`, `consumeRate`, `ackRate` em `GroupStats`): uma janela só para os `stats.topics.top-groups` maiores grupos de cada tópico, recalculados na leitura de `/groups?top=N`, e as taxas ausentes nos demais (D92) |

### Observabilidade e API

| Código | Tarefa |
|---|---|
| **PRB-050** | A exportação OTLP lê só o essencial das variáveis `OTEL_*`: ler `OTEL_EXPORTER_OTLP_TIMEOUT` e `OTEL_EXPORTER_OTLP_COMPRESSION` no `config/otlp`, as variáveis por sinal nas métricas, e pôr `trace_id` e `span_id` no log JSON quando o span for amostrado |
| **PRB-071** | A permissão de cada rota só está na descrição do OpenAPI: uma extensão `x-required-permission` em cada operação, com um teste que a confira com o `need()` de `http/auth` |
| **PRB-072** | Os relatórios do backup em S3 e os `signals` do status de um nó são `object` sem campos no OpenAPI: uma `struct` (ou um gêmeo em `http/openapi/schemas.rs`) para cada um |
| **PRB-162** | O status dos gateways não conta mensagens, só conexões e chamadas: contá-las onde o gancho de cada protocolo for barato e acrescentar `messagesIn`/`messagesOut` ao `GET /nodes/{nodeId}/gateways` |

### Conectores e ferramentas

| Código | Tarefa |
|---|---|
| **PRB-080** | O cliente `asyncio` do Python roda o transporte em threads de trabalho: medir com muitos long pollings concorrentes; se importar, um HTTP/1.1 próprio sobre os *streams* do `asyncio` |
| **PRB-081** | Node.js e Python repetem uma chamada que falhou com `ECONNRESET` numa conexão do pool fechada pelo servidor, então uma publicação não-FIFO já aplicada poderia ser entregue duas vezes: medir a frequência; se importar, `Connection: close` nas publicações sem `deduplicationId`, ou repetir só verbos idempotentes |
| **PRB-101** | O conector PHP não renova a invisibilidade enquanto um handler roda (uma thread só): uma renovação opcional por `pcntl_alarm` com `pcntl_async_signals` (PHP 7.1+, não no Windows) |
| **PRB-102** | O `request_timeout` do Ruby limita cada espera pela resposta, não a chamada inteira: um HTTP/1.1 próprio sobre `TCPSocket`, como o conector Rust tem |
| **PRB-109** | Só o conector Go administra tokens: as cinco chamadas de `/tokens` em todos os conectores e um cenário de contrato com a autenticação ligada, quando um segundo conector precisar |
| **PRB-110** | Parte do provider Pulumi não é provada por um programa: um programa mínimo em .NET e em Go em `examples/`, um passo no `verify` que instala os pacotes publicados (npm, PyPI, NuGet) e roda `pulumi preview`, e os cenários num executor que o `uc_coverage` leia (UC-IAC-025, 026, 030 a 034) |
| **D223** | O SDK Java do provider Pulumi, no primeiro pedido: `java` no `generate.sh` e no `package.sh`, um job de publicação no Maven Central (a conta e o namespace já existem, D242) e a configuração em [27-ci-cd.md](27-ci-cd.md#provider-pulumi) |
| **D224** | A listagem no Pulumi Registry, depois da primeira versão final publicada e conferida: `docs/_index.md` e `docs/installation-configuration.md` no espelho e o pull request para o `pulumi/registry` |
| **PRB-112** | Com `emptyDir`, o nó mede o disco da máquina, não o limite do volume: uma chave com a capacidade do volume (por exemplo `storage.capacity`), que o chart preencheria com o `sizeLimit` |

### Gateways

| Código | Tarefa |
|---|---|
| **PRB-115** | As entregas empurradas do AMQP (`basic.consume`) não contam no limite de taxa: contar cada entrega no balde do token, com o crédito esperando fichas |
| **PRB-117** | O certificado do AMQPS é lido só na partida: observar os arquivos e trocar o acceptor |
| **PRB-120** | As entregas de um consumidor AMQP não contam como uso de uma fila volátil: o núcleo de stream tocar a fila a cada retirada |
| **PRB-121** | Os tetos de `gateway.amqp.*` são valores iniciais: medir com o sistema `taba-amqp` do benchmark e ajustar os padrões |
| **PRB-123** | Os frameworks sobre os clients AMQP (Spring AMQP, MassTransit, Celery) fora da suíte de broker: `frameworks/amqp/` em `connectors/gateway-contract-broker`, um teste curto por framework, no RabbitMQ e no Taba |
| **PRB-144** | Um heartbeat Kafka por outro nó é um rebalanceamento: guardar os membros Kafka no grupo do motor de streams (no primário da partição 0), para qualquer nó responder |
| **PRB-146** | Um commit de um membro Kafka encerra as concessões dos membros nativos do mesmo grupo: uma rota de commit do motor que move o offset confirmado sem encerrar as concessões |
| **PRB-147** | Um client Kafka não produz num distribuidor: mostrar um distribuidor cujos alvos são todos streams como um tópico com as partições de um alvo, e mandar o lote a cada alvo |
| **PRB-148** | Cada consumidor AMQP de uma fila stream é um leitor próprio da API de cliente: uma sessão do motor de stream com entrega empurrada, como a das filas, e os registros contados no `queue.declare-ok` |

### Streams

| Código | Tarefa |
|---|---|
| **PRB-136** | Um primário novo copia antes de liderar, então as escritas das suas partições esperam a cópia (a D290 previa o dono anterior liderando até o novo alcançar). Decidir com o benchmark de uma entrada sob carga: um passo "líder até ficar pronto" por partição no anel, ou manter a cópia e torná-la rápida (PRB-130, PRB-131) |
| **PRB-130** | Um nó que volta com o disco vazio copia de novo todas as partições que possui, ao mesmo tempo: um teste medido com um log de 1 GB do que trafega entre os nós |
| **PRB-131** | A cópia de um nó que entra disputa disco e rede com os clientes: um limite de cópia (`stream.replica.catch-up.*`), medido com o benchmark |
| **PRB-135** | Com poucas partições, um nó pode liderar mais que os outros: medir no benchmark e rever a escolha dos primários se for o gargalo |
| **PRB-137** | O fetch entre nós trafega como JSON com base64: um corpo binário com os lotes como estão em disco |
| **PRB-138** | `/stats/topics` e as métricas de tópico veem um stream como distribuidor: os contadores do stream (fim, confirmado, atraso dos grupos) e uma resposta própria na rota de grupos |
| **PRB-139** | As pastas de um stream apagado com o nó fora ficam no disco dele: limpá-las na partida e um teste de partida a frio com streams em `tests/stream_cluster.rs` |
| **PRB-149** | O bucket de um stream compactado guarda todas as versões: compactar também no bucket, reescrevendo os objetos antigos a partir dos segmentos compactados |
| **PRB-151** | Uma leitura do bucket baixa o objeto inteiro e o nó guarda só os quatro últimos: leitura por `Range` com um índice pequeno por objeto, ou um cache com tamanho na configuração |
| **PRB-152** | Uma partição escrita de novo com o S3 fora, depois de perdidas todas as cópias, fica abaixo do fim do bucket: guardar o fim do bucket no cluster e recusar liderar abaixo dele enquanto o S3 não responder |
| **PRB-150**, **PRB-155** | As operações de stream (leitura por offset, grupos, `cleanupPolicy`, `localTtl`, `localMaxBytes`, tombstone pelo nome) nos conectores Java, Node.js, Python, Go, PHP e Ruby, no Terraform e no Pulumi, sobre `connectors/contract/scenarios/stream.scn`; depois o modo stream do driver em `connectors/omb` (marco 7, fase 10) |
| **PRB-156** | A latência de um stream em três nós pelo gateway Kafka é alta (p50 121 ms contra 10 ms do Kafka a 10 000 msg/s), com causa não identificada: medir com `bench/profile.sh` num cluster e repetir com três rodadas antes de mudar algo |
| **PRB-157** | O benchmark às vezes não registra o início da fase medida (`raw/<célula>.t0` vazio): ver em `bench_wait_measure_start` (`bench/lib.sh`) por que o marcador não é achado |

### Testes, CI e segurança

| Código | Tarefa |
|---|---|
| **PRB-154** | Os drivers de contrato AMQP em Go e C# dormem 50 ms depois de um erro do broker antes de perguntar à biblioteca se o canal ou a conexão fechou: esperar o aviso de fechamento da biblioteca em cada driver, verificado com as suítes de broker contra o RabbitMQ e o Taba ([KI-046](36f-problemas-conhecidos.md#ki-046-testes-que-ainda-dependiam-de-tempo)) |
| **PRB-073** | O `cargo audit` ignora o `RUSTSEC-2026-0387` (`crypto-bigint` 0.5.5, que só o SigV4a alcança; o backup assina com SigV4): quando o `aws-sigv4` depender de `crypto-bigint` >= 0.7.6, `cargo update -p aws-sigv4` e apagar a linha de `.cargo/audit.toml` |

## Fora do escopo (por enquanto)

Interface gráfica de administração; autenticação avançada (OAuth/OIDC, política por operação); processamento de streams (ler o histórico de novo é o que um tópico stream faz, marco 7); **multi-região** (e com ela shovel e federation, D361); os conectores **C** e **C++** (fase 2 do marco 2, D68.4). Itens fora do escopo podem ser reavaliados.

## Fontes e provas

- `doc/08c-proximos-passos.md` (os passos da 0.1 e o "depois"), `doc/08b-pendencias.md` (as pendências por marco), `connectors/README.md` (o estado dos conectores), `21-pipeline-ci-cd.md` e `.github/` (o que falta no CI).
- Os estados ✅/⬜ foram conferidos contra o repositório (existência de pastas, de workflows, de manifestos) e contra execuções reais descritas em [23-operacao.md](23-operacao.md).
