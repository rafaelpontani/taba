---
título: Roadmap
resumo: O que já está pronto (a versão 0.1) e o que vem a seguir, em marcos — versionamento do contrato de cliente, demais conectores, publicação, Kubernetes, operação, os recursos mais usados do RabbitMQ e do Kafka — com as pendências que cada marco fecha.
tipo: referência
status: parcial
verificado-em: 2026-12-08 @ fbafc99
fontes: [connectors/README.md, doc/pt-BR/30-decisoes.md, doc/pt-BR/31-pendencias.md]
---

# Roadmap

> Este é o **plano de próximos passos**, só com o que está **aberto** (o feito está resumido em "Onde estamos"). As dúvidas e problemas citados estão em [31-pendencias.md](31-pendencias.md); o que já foi decidido, em [30-decisoes.md](30-decisoes.md). Regra do projeto: ao fechar uma pendência, apague a entrada e a referência aqui.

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

> ⚠️ **Ressalvas da 0.1** (achadas ao documentar, ver [31-pendencias.md](31-pendencias.md) "Descobertas"): parar o cluster **inteiro** perde mensagens e tópicos; perder **dois nós seguidos** trava o cluster; `scope=cluster` das métricas de tópico não agrega entre nós; sete parâmetros de configuração não têm efeito.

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

Decisões que precisam estar fechadas: **D68** (versões-base das linguagens ainda por fazer), **D70.1** e **D70.2** (nomes de organização e pacote; espelho do PHP; versões independentes).

### Marco 3 — Publicação

| Item | Detalhe |
|---|---|
| Pacotes 🟡 | nuget.org (`Taba.*`), crates.io (`taba-client`, `taba-cli`) npm (`taba-client`, D229), PyPI (`taba-client`, D230) e RubyGems (`taba-client`, D232) automatizados no `release.yml` por Trusted Publishing, o Maven Central (`io.github.rafaelpontani:taba-client`, D242) por um token e uma assinatura GPG, e o módulo Go por uma tag `connectors/go/vX.Y.Z` (D231), ligados pelas variáveis `PUBLISH_CRATES`, `NUGET_USER`, `CONNECTOR_NPM`, `CONNECTOR_PYPI`, `CONNECTOR_RUBYGEMS`, `CONNECTOR_MAVEN` e `CONNECTOR_GO` ([27-ci-cd.md](27-ci-cd.md#publicação-e-metadados)); falta o Packagist (PHP, PRB-079); enquanto isso os arquivos são anexados à Release (D70.3). **Não podem ser apagados** |
| Imagens ✅ | Docker Hub e GHCR, com o mesmo digest em todas as tags ([27-ci-cd.md](27-ci-cd.md#tags-docker-e-tags-flutuantes)) |
| Repositório público ⬜ | Hoje privado; a publicação definitiva é uma decisão do dono |

### Marco 4 — Operação em produção

| Item | Detalhe | Fecha |
|---|---|---|
| **Kubernetes** 🟡 | Chart Helm pronto e testado em kind ([34-chart-helm.md](34-chart-helm.md)); falta a validação em um cluster de verdade (sondas, parada com drain, `Service` interno da porta do cluster) e publicar o chart | RNF-10 |
| **Exclusão forçada** ⬜ | Rota manual de exclusão para destravar um cluster em `quorum-lost` (hoje a saída é reiniciar tudo; a retomada do cluster restaura o que estava em disco); ver "Evolução futura" do protocolo de cluster | Descoberta C |
| **ID estável entre vidas** ⬜ | Reaproveitar o ID de um nó que volta para ressincronizar só o delta, sem trazer de volta o nó desatualizado (D176) | Retomada do cluster |
| **Escrita em disco no commit** ⬜ | Gravar em disco ao confirmar, para preservar também o que estava só em memória numa queda total (D176) | Retomada do cluster |
| **Backup e restauração** 🟡 | ✅ Feito: backup opcional em S3 (segmentos, diário, definições, batimento, restauração, evicção, flush, parada do cluster; [33-backup-s3.md](33-backup-s3.md)). ⬜ Falta: compactar o diário (PRB-053), recuperar mais cedo os segmentos de um primário que deixou de sê-lo (PRB-054), restaurar sem ler os segmentos inteiros (PRB-055), apagar do bucket definições removidas com o gestor fora do ar (PRB-056), validar contra um MinIO/AWS reais (o teste de hoje usa um S3 de mentira em HTTP) e medir a latência de publicação com e sem S3 | Descoberta J |
| **Agregação entre nós das métricas de tópico** ⬜ | A rota interna e o `fan-out` (com `stats.topics.cache-ttl`) | Descoberta A |
| **Benchmarks** 🟡 | ✅ Feito: o script comparativo local `bench/run.sh` (OMB em Docker contra Kafka, Redpanda, RabbitMQ e NATS JetStream; [38-benchmarks.md](38-benchmarks.md)). ⬜ Falta: uma rodada `standard` publicada, a medição do cluster de três nós e o benchmark de regressão no CI | RNF-02 |

### Marco 5 — Fechar as pendências de calibragem

As pendências "sem bloqueio" de [31-pendencias.md](31-pendencias.md) são, em sua maioria, **calibragem** ou decisões pequenas:

| Grupo | Itens |
|---|---|
| Padrões de configuração | **D84** (rate limit), **D90** (limiares das condições de tópico), **D91** (métricas de tópico em `/metrics`), **D89** (teto da deduplicação FIFO), **D87** (teto de filas voláteis), **D85** |
| Memória do índice de entrega | **D88**, **PRB-020**: falta o padrão de `delivery.fair.max-groups` e o teto na fila FIFO e na tabela de réplicas |
| Drain | **D75** (drain pela API que estoura o prazo), **D77**, **PRB-005** (recusa o ack em drain) |
| Segurança | **D76** (filtro de IPs vs. health checks), **PRB-015** (`X-Forwarded-For` forjável com a lista vazia), **PRB-017** |
| Cluster | **D93**, **D99**, **D102**, **D104**, **D109**, **D120**, **PRB-051** (IP de saída) |
| Observabilidade | **D117**, **D118**, **PRB-026** (métricas de processo só no Linux), **PRB-050** (limites do OTLP), **PRB-025**, **PRB-039** |
| Portabilidade | **D80** (nomes reservados do Windows), **PRB-008** |

### Marco 6 — Documentação e repositório

| Item | Detalhe |
|---|---|
| **Idioma da raiz** ✅ | `README.md` e `AGENTS.md` em **en-US**, apontando para `doc/README.md` (que lista a documentação de cada idioma) |
| **`uc_coverage` lendo os catálogos novos** ✅ | Lê os cartões de `26a`/`26b`; falta um gerador que os mantenha ([31-pendencias.md](31-pendencias.md), item E) |
| **Diagramas desta documentação** ✅ | Os 31 pontos estão desenhados (índice em [24-convencoes.md](24-convencoes.md#índice-dos-diagramas)); a fonte é o JSON do Archify |
| **Verificação automática** ⬜ | `node doc/pt-BR/scripts/verificar.mjs` e `verificar-idiomas.mjs` num job de PR ([27-ci-cd.md](27-ci-cd.md)) |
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

O que uma aplicação escrita para o RabbitMQ ou o Kafka mais usa e os gateways ainda recusam ou não atendem ([39-gateway.md](39-gateway.md#diferenças-do-rabbitmq), [39-gateway.md](39-gateway.md#diferenças-do-kafka)), a partir de um levantamento de 2026-12-08 (RabbitMQ 4.3/4.4, Kafka 4.2). Não há pesquisa pública com o uso de cada recurso, então o **valor** é um julgamento a partir do que os frameworks e as ferramentas comuns pedem por padrão: **0 a 10** para quem usa ou contrata o Taba (10: sem ele a maioria das aplicações daquele protocolo não migra). A **dificuldade** é uma primeira estimativa: **baixa** (dias, um módulo), **média** (uma a duas semanas, alguns módulos e os testes de contrato), **alta** (semanas, o motor ou o cluster) ou **muito alta** (meses, um subsistema novo). Cada item vira um plano em `doc/plans/` na sua branch de trabalho antes de começar; a dúvida aberta de cada um está em [31-pendencias.md](31-pendencias.md).

| # | Item | Protocolo | Dificuldade | Valor | Plano | Fecha |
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

## Fora do escopo (por enquanto)

Interface gráfica de administração; autenticação avançada (OAuth/OIDC, política por operação); processamento de streams (ler o histórico de novo é o que um tópico stream faz, marco 7); **multi-região** (e com ela shovel e federation, D361); os conectores **C** e **C++** (fase 2 do marco 2, D68.4). Itens fora do escopo podem ser reavaliados.

## Fontes e provas

- `doc/08c-proximos-passos.md` (os passos da 0.1 e o "depois"), `doc/08b-pendencias.md` (as pendências por marco), `connectors/README.md` (o estado dos conectores), `21-pipeline-ci-cd.md` e `.github/` (o que falta no CI).
- Os estados ✅/⬜ foram conferidos contra o repositório (existência de pastas, de workflows, de manifestos) e contra execuções reais descritas em [23-operacao.md](23-operacao.md).
