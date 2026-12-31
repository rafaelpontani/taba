---
título: Novidades
resumo: "O que cada versão do Taba trouxe, da mais nova para a mais antiga: as principais funcionalidades de cada lançamento em poucas linhas, com links para os documentos que as descrevem. A seção de uma versão também é o topo da sua Release no GitHub."
tipo: referência
status: estável
verificado-em: 2026-12-31
fontes: [.github/scripts/release-notes.sh, .github/workflows/release.yml, .github/workflows/ci.yml, AGENTS.md]
---

# Novidades

O que cada versão do Taba trouxe, da mais nova para a mais antiga. Cada versão sai ao mesmo tempo como imagens Docker, chart Helm, pacotes dos conectores e uma [Release no GitHub](https://github.com/rafaelpontani/taba/releases). A seção de uma versão aqui é o topo da sua Release (em inglês, a partir de [54-whats-new.md](../en-US/54-whats-new.md)), e a lista completa dos commits vem abaixo, em **Changelog**. As versões que só corrigiram bugs ou atualizaram dependências não aparecem: a Release delas tem os detalhes.

Como esta página é mantida e como chega à Release: [27-ci-cd.md](27-ci-cd.md#notas-da-release) (D368).

## Próxima versão

_Nada ainda._

## v0.3.39 (2026-12-31)

### Saiba quantos workers ouvem cada fila

- **`waitingConsumers` diz quantos workers estão esperando uma mensagem agora**, no cluster todo: chamadas em long polling e assinaturas AMQP ([13-observabilidade.md](13-observabilidade.md#há-um-worker-ouvindo)).
- **`emptyReceives` conta as leituras que voltaram em branco**, como a `NumberOfEmptyReceives` do SQS, e `emptyReceiveRate` as dá por segundo. Se ela cresce, há workers na fila e nada para eles fazerem.
- **Em todo lugar onde você já olha:** em `GET /stats/topics`, no Prometheus (`taba_topic_waiting_consumers`, `taba_topic_empty_receives_total`) e no OTLP, com um exemplo de alerta para uma fila sem worker.

### Leia uma mensagem longa até o fim

- **O corpo de uma mensagem aberta rola**, como enviado, formatado ou em base64, com as setas, as páginas ou a roda do mouse ([20b-cli-ui.md](20b-cli-ui.md#mensagens-de-um-tópico)).
- **`/` busca um texto nele**: todas as ocorrências ficam destacadas enquanto você digita, e `n` e `N` vão de uma a outra.
- **JSON grande também é formatado**: a mensagem guarda até 1 MiB do corpo, e não 16 KiB.

### Ache uma fila entre centenas no `taba-cli tui`

- **`/` filtra enquanto você digita**, do mesmo jeito em todas as abas, e apagar o texto mostra tudo de novo. O filtro continua ligado enquanto você abre uma fila, volta ou troca de aba ([20b-cli-ui.md](20b-cli-ui.md#o-filtro)).
- **Nomes longos ficam legíveis.** A linha selecionada mostra o nome inteiro, em quantas linhas precisar, e as outras mantêm o começo e o fim.
- **Uma tecla mudou:** na aba Transações, `f` abre uma pelo `id`; `/` agora é o filtro ali também.

## v0.3.38 (2026-12-25)

### Toda mensagem pronta é encontrada depois de uma falha de rede

- **Nenhum nó fica de fora do consumo.** Depois de uma falha de rede, um nó podia continuar tratando como caído outro ao qual já estava conectado de novo. Um `GET` nele não trazia as mensagens desse outro nó, que só saíam pelos outros endereços do cluster. Agora vale a conexão que está de pé ([07-cluster.md](07-cluster.md)). Nenhuma mensagem se perdia: elas continuavam na fila.

## v0.3.37 (2026-12-25)

### Um stream com registros nunca é dado por vazio

- **`DELETE ?ifEmpty=true` seguro logo depois de um reinício.** Um stream cujo primário tinha acabado de reiniciar podia ser dado por vazio e apagado com os registros. A verificação agora olha o próprio log, então qualquer registro mantém o stream, confirmado ou não ([53-streams.md](53-streams.md#apagar-um-stream)).
- **`PUT ?recreate=if-empty` também protege os streams.** Mudar um campo que só vem com um stream novo, como o `cleanupPolicy`, agora responde `409 topic.not-empty` enquanto o stream retém um registro; antes, ele era recriado e os registros se perdiam ([16-api-cliente.md](16-api-cliente.md#criar-ou-atualizar-um-tópico-put-topicstopic)).
- **Atualização recomendada** se você usa uma dessas opções em streams, diretamente ou pelos providers Terraform e Pulumi.

## v0.3.36 (2026-12-24)

### Dependências em dia

- **Imagens no Alpine 3.25.1.** As imagens do nó e do `taba-cli` partem da base atual do Alpine, ainda fixada por digest.
- **Bibliotecas do nó atualizadas.** O SDK da AWS que grava o backup em S3, o gRPC da exportação de telemetria e as bibliotecas de tracing estão nas versões compatíveis mais recentes. Nada muda nas APIs, na configuração ou no disco: atualizar é só trocar a versão.

## v0.3.35 (2026-12-24)

### taba-cli no Windows e no macOS, sem Docker e sem Rust

- **Um binário para cada sistema.** Toda versão agora tem o `taba-cli` para Windows e macOS, x64 e arm64, ao lado dos de Linux. Os instaladores o baixam e conferem o SHA256; no Windows um `.msi` o instala para o seu usuário, sem administrador, o põe no PATH e o lista em "Aplicativos instalados" ([20-cli.md](20-cli.md#instalar-e-atualizar)).
- **Pacotes para Linux.** Cada versão tem um `.deb` e um `.rpm` do `taba-cli`, para amd64 e arm64, e o instalador os usa onde a distribuição tem um dos dois.
- **`taba-cli upgrade`.** Um comando traz a última versão para o sistema em que você está, a confere e a executa uma vez antes de trocar a atual; se algo falhar, fica o que você tinha. `--check` só diz se há uma mais nova.
- **`subscribe --exec` no Windows aceita aspas.** Um comando com um caminho ou argumento entre aspas agora chega ao `cmd` como você o digitou.

## v0.3.34 (2026-12-23)

### Transações: tudo ou nada, do seu código, do Kafka e do RabbitMQ

- **Confirmar e publicar num passo só.** Um programa que lê um pedido, publica a fatura e confirma o pedido pode parar em qualquer ponto sem perder nem repetir a fatura: o `POST /transactions` aplica tudo ou nada, sobre filas, filas FIFO, distribuidores e streams, caia o nó que cair ([55-transacoes.md](55-transacoes.md)).
- **Nada a aprender no handler.** Nos oito conectores, o que um handler publica com a transação do seu contexto sai junto com a confirmação da mensagem; se ele falha, nada sai. No `taba-cli`, `transaction commit` e `transaction get` ([21-conectores.md](21-conectores.md#transações)).
- **Transações do Kafka.** O produtor transacional, os offsets na transação e o `read_committed` funcionam com os clients nativos, mudando só o endereço e as credenciais ([39-gateway.md](39-gateway.md#transações-do-kafka)).
- **Transações do RabbitMQ.** O `tx.select`, o `tx.commit` e o `tx.rollback` funcionam com os clients nativos, e o commit é atômico entre filas, o que o RabbitMQ não promete ([39-gateway.md](39-gateway.md#transações-do-amqp)).
- **Veja e experimente numa tela.** Na interface em tela cheia do `taba-cli`, `T` começa uma transação e as teclas de sempre a preenchem: nada acontece até você confirmar, e então tudo acontece. Uma aba mostra as últimas transações do cluster, nativas, do RabbitMQ e do Kafka, com o fim que cada uma teve, e abre cada uma para mostrar as suas mensagens e, se foi abortada, qual delas não passou ([20b-cli-ui.md](20b-cli-ui.md#transações)).
- **Streams com gráficos como as filas.** Na lista de tópicos do `taba-cli`, um stream agora também tem os seus gráficos sob a tabela: o atraso dos grupos, o que entra e o que cada grupo processa por segundo, e o fim das partições ([20b-cli-ui.md](20b-cli-ui.md#gráficos-de-um-stream)).
- **Offsets que não voltam.** O offset confirmado de um grupo de consumidores é confirmado pelo quórum: a queda de um nó não faz mais um grupo reler o que já tinha confirmado ([53-streams.md](53-streams.md#grupos-de-consumidores)).
- **Um ack que nunca fica preso.** Uma confirmação interrompida no meio pela perda de um nó não impede mais que a mensagem receba o ack de novo ([12-entrega.md](12-entrega.md)).
- **Ao atualizar:** as transações se ligam sozinhas quando todo nó roda esta versão. Até lá, o `POST /transactions` responde `409` com `Retry-After`.

## v0.3.33 (2026-12-22)

### SQLite e dependências mais novos por dentro

- **SQLite 3.55.0.** O SQLite embutido no nó passa da 3.54.1 para a 3.55.0 (`rusqlite` 0.44). Não há nada a configurar ([05-dependencias.md](05-dependencias.md)).
- **Dependências em dia.** A biblioteca de TLS (`rustls` 0.23.49, no nó e no conector Rust: `taba-client`, `taba-cli`), o runtime assíncrono (`tokio` 1.54.2) e o SDK da AWS usado no backup em S3 foram atualizados.

## v0.3.32 (2026-12-15)

### TLS pronto para a era quântica e auditoria de dependências limpa

- **Troca de chaves pós-quântica no TLS do Taba.** O canal do cluster, os gateways SQS, SNS, AMQP e Kafka, a exportação OTLP e o conector Rust (`taba-client`, `taba-cli`) passam a usar o provedor `aws-lc-rs` do `rustls`, que negocia o grupo híbrido `X25519MLKEM768` quando o outro lado o oferece ([05-dependencias.md](05-dependencias.md)).
- **Dependências em dia e sem avisos conhecidos.** O `ecdsa` (RUSTSEC-2026-0675) e os crates retirados do crates.io foram atualizados, junto com as demais atualizações do Dependabot da semana; as varreduras das dependências passam sem nenhuma exceção nova.

## v0.3.31 (2026-12-12)

### O RPC e as mensagens atrasadas do RabbitMQ, e o Kafka Connect, no Taba sem mudar nada

O Marco 8 traz as funcionalidades que impediam aplicações reais de broker de virem para o Taba. Elas são provadas como todo o resto: os clientes nativos de seis linguagens rodam os mesmos cenários contra o Taba e contra o RabbitMQ e o Apache Kafka de verdade.

- **Mensagens atrasadas para aplicações RabbitMQ.** O exchange `x-delayed-message` do plugin de mensagens atrasadas funciona como é: o `x-delay` segura cada publicação, gravada e replicada pelo Taba, e não guardada em memória ([39-gateway.md](39-gateway.md#exchanges-e-bindings)).
- **RPC com direct reply-to.** O `amq.rabbitmq.reply-to` funciona: a resposta chega ao canal que perguntou, a partir de qualquer nó do cluster ([39-gateway.md](39-gateway.md#direct-reply-to)).
- **Kafka Connect e Schema Registry.** Um worker distribuído do Kafka Connect e o Confluent Schema Registry rodam contra o gateway Kafka sem mudança: os conectores sobem, guardam o seu estado e sobrevivem a um reinício ([39-gateway.md](39-gateway.md#kafka-connect-schema-registry-e-kafka-streams)).
- **Lotes Kafka comprimidos.** Os produtores podem manter gzip, snappy, lz4 ou zstd ligados; o Taba grava os registros sem compressão, e qualquer leitor os recebe.
- **APIs de administração do Kafka.** `ListGroups`, `DescribeGroups`, `DescribeConfigs`, `AlterConfigs`, `IncrementalAlterConfigs` e `OffsetForLeaderEpoch`: as ferramentas de administração e as interfaces do Kafka veem os grupos e mudam as configurações dos tópicos.

## v0.3.30 (2026-12-11)

### O operador decide quando um nó se foi

- **Exclusão forçada de um nó.** `POST /cluster/nodes/{nodeId}/exclude` tira do cluster um nó que não vai voltar, sem esperar a votação ([07-cluster.md](07-cluster.md)).
- **Métricas de tópico do cluster todo.** A porta de operação de qualquer nó responde as métricas dos tópicos consolidadas no cluster ([13-observabilidade.md](13-observabilidade.md)).
- Toda versão agora é validada de ponta a ponta (cluster de três nós, nós derrubados, nenhuma mensagem perdida, backup e restauração no S3) nas suas próprias imagens antes de a tag existir.

## v0.3.28 (2026-12-08)

### Uma interface de Kafka e um painel dos gateways no seu terminal

- **Streams na TUI.** O `taba-cli` navega num stream como numa interface de Kafka: as partições com os seus offsets, o atraso de cada grupo de consumidores e os registros de uma partição ([20b-cli-ui.md](20b-cli-ui.md#partições-de-um-stream)).
- **Aba Gateways.** Conexões, requisições e erros dos gateways SQS, SNS, AMQP e Kafka, por nó e protocolo, com gráficos ([20b-cli-ui.md](20b-cli-ui.md#gateways)).

## v0.3.27 (2026-12-06)

### Streams e Kafka: um log e uma fila no mesmo cluster

- **Tópicos do tipo stream.** Um log particionado e replicado no estilo do Kafka, ao lado das filas, no mesmo cluster e na mesma API: offsets, grupos de consumidores, produtores idempotentes, retenção ([53-streams.md](53-streams.md)).
- **Gateway Kafka.** Os clientes Kafka (Java, librdkafka, franz-go, kafka-python, kafkajs) produzem e consomem nos streams do Taba ([39-gateway.md](39-gateway.md#kafka)).
- **Filas do tipo stream no AMQP.** `x-queue-type: stream` pelo gateway AMQP é um stream do Taba ([39-gateway.md](39-gateway.md#filas-do-tipo-stream)).
- Um distribuidor também copia as suas publicações para streams: uma publicação alimenta filas e logs ao mesmo tempo.
- **Site da documentação**, com guias de instalação, a arquitetura em resumo e tutoriais em todas as linguagens dos conectores ([rafaelpontani.github.io/taba](https://rafaelpontani.github.io/taba/)), e um benchmark comparativo que você roda contra Kafka, Redpanda, RabbitMQ e NATS ([38-benchmarks.md](38-benchmarks.md)).

## v0.3.26 (2026-12-03)

### Traga as suas aplicações RabbitMQ

- **Gateway AMQP 0-9-1.** Os clientes do RabbitMQ se conectam ao Taba sem mudar o código: filas de trabalho, exchanges `fanout`, `direct`, `topic` e `headers`, dead-letter e TTL, confirmações do publicador, `basic.qos`, `basic.get` e `basic.consume` ([39-gateway.md](39-gateway.md#amqp-0-9-1)).
- O `taba gateway check-amqp` lê as definições exportadas de um RabbitMQ e diz, antes da mudança, o que o Taba recusaria ([39-gateway.md](39-gateway.md#antes-de-migrar-check-amqp)).
- Como migrar, passo a passo: [52-tutorial-vindo-do-sqs-e-rabbitmq.md](52-tutorial-vindo-do-sqs-e-rabbitmq.md).

## v0.3.17 a v0.3.21 (2026-11-17 a 2026-11-19)

### Instale o conector pelo registro da sua linguagem

- Os conectores são publicados a cada versão no registro de cada linguagem: npm e PyPI (`taba-client`), o proxy de módulos do Go, RubyGems e Maven Central, além de crates.io e nuget.org ([21-conectores.md](21-conectores.md)).
- O provider Pulumi está no npm (`pulumi-taba`), e o driver do OpenMessaging Benchmark vai anexado a cada Release.

## v0.3.9 (2026-11-08)

### Pulumi

- **Provider Pulumi**, com SDKs para TypeScript, Python, .NET e Go: tópicos, tokens e streams como código ([41-pulumi.md](41-pulumi.md)).

## v0.3.8 (2026-11-08)

### Terraform e OpenTofu

- **Provider para Terraform e OpenTofu**, nos dois registros: tópicos, distribuidores e tokens como código ([40-terraform.md](40-terraform.md)).
- `PUT /topics/{topic}` cria ou atualiza um tópico numa chamada só, e `DELETE ?ifEmpty=true` só o apaga quando está vazio ([16-api-cliente.md](16-api-cliente.md)).

## v0.3.7 (2026-11-06)

### Go, PHP e Ruby

- **Conectores Go, PHP e Ruby**, com as mesmas operações e os mesmos testes de contrato dos outros ([21-conectores.md](21-conectores.md)).

## v0.3.5 (2026-11-05)

### Traga as suas aplicações AWS SQS e SNS

- **Gateway SQS e SNS.** As aplicações que usam o SDK da AWS falam com o Taba mudando só o endpoint: filas, FIFO, lotes, visibilidade, dead-letter, tópicos e assinaturas do SNS ([39-gateway.md](39-gateway.md)).

## v0.3.4 (2026-11-04)

### Publicação com atraso

- Uma mensagem pode ser publicada com `delaySeconds` e nasce invisível até o atraso passar ([12-entrega.md](12-entrega.md#publicação-com-atraso)).

## v0.3.3 (2026-11-03)

### Clusters mais rápidos

- Um cluster de três nós consome tão rápido quanto publica: as operações entre nós viajam em lotes protobuf, os corpos ficam no banco do tópico com group commit, e o caminho da publicação perdeu locks, trocas de thread e cópias ([38-benchmarks.md](38-benchmarks.md)).
- **Driver do OpenMessaging Benchmark**, para medir o Taba com a mesma ferramenta dos outros brokers ([21-conectores.md](21-conectores.md#driver-do-openmessaging-benchmark-connectorsomb)).

## v0.3.2 (2026-10-28)

### Java, Node.js e Python

- **Conectores Java, Node.js e Python**, ao lado dos de Rust e C# ([21-conectores.md](21-conectores.md)).

## v0.2.0 (2026-10-25)

### Um cluster que volta sozinho

- **Partida a frio e restauração.** Um cluster que caiu inteiro volta sozinho, e um que perdeu os discos volta do backup no S3 ([07-cluster.md](07-cluster.md#10-retomada-após-uma-queda-total), [33-backup-s3.md](33-backup-s3.md)).
- **Atualização rolling**: uma versão nova substitui os nós um de cada vez, sem parar ([23-operacao.md](23-operacao.md#atualizar-a-versão-rolling)).
- Documentos **OpenAPI 3.1** das APIs de cliente e de monitoramento ([15-api-visao-geral.md](15-api-visao-geral.md)).

## v0.1.0 (2026-10-19)

### A primeira versão

- Filas e distribuidores na mesma API HTTP, um cluster replicado com quórum, FIFO, dead-letter, backup no S3, OpenTelemetry, TLS mútuo entre os nós, o chart Helm, o `taba-cli` com a sua interface de terminal e os conectores Rust e C# ([01-visao-geral.md](01-visao-geral.md)).

## Fontes e provas

- `.github/scripts/release-notes.sh` (a seção de uma versão, para a Release), o job `finalize` do `.github/workflows/release.yml` (que a escreve no topo da Release) e o job `release-notes` do `.github/workflows/ci.yml` (um pull request "Release vX.Y.Z" precisa da sua seção, nos dois idiomas).
- As Releases de todas as versões, com a lista completa dos commits: [github.com/rafaelpontani/taba/releases](https://github.com/rafaelpontani/taba/releases).
