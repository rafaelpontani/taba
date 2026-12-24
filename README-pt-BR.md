<p align="center">
  <img src="doc/diagrams/img/pt-BR/hero.gif" width="100%" alt="Taba: mensageria open source eficiente (filas, FIFO, pub/sub e streams) que escala e se gerencia sozinha, numa só imagem Docker. Animação: 3 nós, cada um desenhado como um prédio de 3 andares. Vários produtores chegam e saem e publicam mensagens; cada mensagem tem um nó primário, que a replica para os outros dois, e todo nó é primário de algumas delas. Os consumidores chegam depois, leem de forma assíncrona e confirmam com um ack.">
</p>

🇺🇸 [English](README.md) | 🇧🇷 **Português (Brasil)**

> 📖 **Documentação oficial: [rafaelpontani.github.io/taba/pt-BR](https://rafaelpontani.github.io/taba/pt-BR/)**: instalação, arquitetura, tutoriais em nove linguagens, a documentação completa e a referência da API.
>
> 🆕 **[Novidades](doc/pt-BR/54-novidades.md)**: o que cada versão trouxe, da mais nova para a mais antiga.

[![Release](https://github.com/rafaelpontani/taba/actions/workflows/release.yml/badge.svg?branch=main)](https://github.com/rafaelpontani/taba/actions/workflows/release.yml) [![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/rafaelpontani/taba/badge)](https://scorecard.dev/viewer/?uri=github.com/rafaelpontani/taba) [![OpenSSF Best Practices](https://www.bestpractices.dev/projects/16831/badge)](https://www.bestpractices.dev/projects/16831) [![SLSA provenance](https://img.shields.io/badge/SLSA-provenance-blue)](#verificando-um-release)

O **Taba** é uma **suíte de mensageria feita para ser eficiente**: filas (como o SQS), filas FIFO, pub/sub (como o SNS) e streams (como o Kafka) na mesma API HTTP, a partir de **uma única imagem Docker** e **sem dependências externas** (sem coordenador, sem banco de dados, sem broker à parte). Ele **se gerencia sozinho**: adicione um nó e o cluster se rebalanceia; retire um e ele entrega o seu trabalho antes de sair, sem downtime; um nó que falha é excluído por votação e volta sozinho. Toda mensagem é replicada entre os nós e mantida em memória, com **backup contínuo no S3**. Vêm junto um **Helm chart**, uma **interface de terminal** e pacotes publicados.

**Traga o código que você já tem.** Uma aplicação escrita para o **AWS SDK (SQS e SNS)**, para um **client de RabbitMQ (AMQP 0-9-1)** ou para um **client do Kafka** roda no Taba **sem mudar o código**: mudam o endereço e as configurações da conexão ([como](#mantenha-o-seu-código-sqs-sns-e-clients-de-rabbitmq-e-kafka)).

O objetivo é fazer o trabalho de um broker de mensagens com **poucos recursos**: pouca CPU e memória por mensagem, poucas máquinas e pouco tempo gasto para operar. Se você quer fugir da cobrança por mensagem, de um cluster de brokers para operar ou da dependência de uma nuvem, o Taba é para você.

## Filas e streams

O Taba é antes de tudo um **broker de mensagens** (filas, FIFO e pub/sub), e também tem **streams**: logs particionados e replicados, com offsets e grupos de consumidores, no mesmo cluster, com a mesma API e os mesmos tokens ([tópicos stream](doc/pt-BR/53-streams.md)). São para trabalhos diferentes:

- **Uma fila** faz no broker o trabalho em volta de cada mensagem: registra a entrega, espera o ack, reentrega no prazo, conta as tentativas e move a mensagem para a fila de mensagens mortas.
- **Um stream** só acrescenta e lê em sequência. O registro fica depois de lido, cada leitor guarda a sua posição (um offset), então o histórico pode ser lido de novo, por quantos grupos de consumidores forem precisos. Confirmar e tentar de novo é trabalho da aplicação.

Use os streams pela API nativa, por **clients do Kafka** (pelo [gateway Kafka](doc/pt-BR/39-gateway.md#kafka)) ou como **filas stream do RabbitMQ** por AMQP 0-9-1 ([como](doc/pt-BR/39-gateway.md#filas-do-tipo-stream)). Eles são novos e têm limites: sem processamento de streams próprio, e as operações de stream só em parte dos conectores ([os limites](doc/pt-BR/53-streams.md#limites-e-o-que-ainda-não-foi-feito)).

Os números de [Desempenho](#desempenho) são de streams, pelo gateway Kafka; as filas contra o RabbitMQ e o NATS, e os clusters de três nós, estão no [guia do benchmark](doc/pt-BR/38-benchmarks.md#resultados).

## Em resumo

| | |
|---|---|
| **Tópicos** | Filas (uma mensagem para um consumidor, reentrega quando não confirmada, dead-letter), filas **FIFO** (ordem por grupo e deduplicação), distribuidores (pub/sub por prefixo de nome) e **streams** (logs particionados lidos por offset) |
| **Cluster** | 3 ou mais nós idênticos, **sem coordenador e sem ponto único de falha**. Um nó que falha é excluído por votação; quando se recupera, volta sozinho |
| **Escala** | **Horizontal**, nos dois sentidos: um nó novo assume a sua parte dos tópicos; um nó que sai faz o drain antes. Autoscaling com KEDA no Kubernetes |
| **Durabilidade** | Cada mensagem é confirmada por um **quorum** de nós (3 cópias por padrão) e copiada **continuamente para o S3** (AWS, SeaweedFS, MinIO, Ceph...) |
| **Implantação** | Uma imagem Docker (58 MB), Docker Compose ou o **Helm chart** em `oci://ghcr.io/rafaelpontani/charts/taba` |
| **Operação** | `taba-cli`, uma linha de comando com **interface de terminal em tela cheia** (saúde do cluster, tópicos, gráficos das filas, streams navegados como numa interface do Kafka com o atraso de cada grupo de consumidores, os gateways de cada nó), além de métricas Prometheus e OpenTelemetry |
| **Compatibilidade** | Aplicações escritas para o **AWS SDK (SQS e SNS)**, para um **client de RabbitMQ (AMQP 0-9-1)** ou para um **client do Kafka** se conectam sem mudar o código ([SQS e SNS](#use-o-aws-sdk-sem-mudar-o-seu-código), [AMQP 0-9-1](#use-um-client-de-rabbitmq-amqp-0-9-1), [Kafka](#use-um-client-do-kafka)) |
| **Clientes** | HTTP simples, de qualquer linguagem; conectores prontos para **Java, C#/.NET, Python, PHP, Ruby, Node.js, Go e Rust** (publicados no crates.io, nuget.org, npm, PyPI, RubyGems, Maven Central e Go module proxy: [pacotes oficiais](#pacotes-oficiais)), todos sem dependências, além de um driver para o [OpenMessaging Benchmark](connectors/omb/README.md) |
| **Licença** | Servidor AGPLv3, conectores Apache-2.0 |

## Mantenha o seu código: SQS, SNS e clients de RabbitMQ e Kafka

Trocar de broker costuma significar reescrever cada produtor e cada consumidor. Trocar para o Taba não: o nó fala os protocolos que as suas aplicações já usam, e toda fila ou stream que elas criam é um tópico comum do Taba, replicada por quórum e com backup no S3.

| A sua aplicação usa | Aponte para o Taba | O que muda |
|---|---|---|
| **Amazon SQS e SNS**, pelo AWS SDK (C#, Java, Python, Node.js, Go, Rust) | `AWS_ENDPOINT_URL_SQS=http://taba:9324` | O endpoint e a chave de acesso ([como](#use-o-aws-sdk-sem-mudar-o-seu-código)) |
| **RabbitMQ**, por um client AMQP 0-9-1 (`RabbitMQ.Client`, `amqp-client`, `pika`, `amqplib`, `amqp091-go`, `lapin`) | `amqp://qualquer-usuario:<token>@taba:5672/` | A URI; a senha é um token do Taba ([como](#use-um-client-de-rabbitmq-amqp-0-9-1)) |
| **Kafka**, pelos clients nativos | `bootstrap.servers=taba:9092` | O endereço, SASL/PLAIN com um token do Taba ([como](#use-um-client-do-kafka)) |
| Nada ainda | `http://taba:8080`, ou um conector em oito linguagens | Você começa pela API nativa ([como](#experimente-em-um-minuto)) |

- **Mais rápido que o broker que ele substitui.** Nos mesmos 4 núcleos, uma aplicação de RabbitMQ publicando pelo gateway AMQP do Taba chegou a **21 mil mensagens por segundo, 1,5 vez o próprio RabbitMQ** (13,9 mil), com p99 menor a 10 mil por segundo ([a medição](doc/pt-BR/38-benchmarks.md#pelo-gateway-amqp)).
- **Provado contra o original.** Os mesmos cenários rodam com o client nativo de cada linguagem contra o Taba e contra a referência: RabbitMQ 3.13 e 4.4 para o AMQP, os emuladores ElasticMQ e moto para o SQS e o SNS. Toda linha tem de passar nos dois ([AMQP](connectors/gateway-contract-broker/README.md), [SQS e SNS](connectors/gateway-contract/README.md)).
- **Sem surpresa em produção.** O que não tem tradução fiel (um tópico SNS FIFO, uma fila de RabbitMQ com prioridade) é **recusado com um erro explícito** na declaração, nunca aceito e degradado em silêncio. Antes de migrar do RabbitMQ, `taba gateway check-amqp` lê as definições que você exportou e lista o que seria recusado.
- **Nada a mais para rodar.** Os gateways ficam dentro de cada nó, na mesma imagem: sem sidecar, sem proxy, sem estado próprio. Qualquer nó atende qualquer conexão.
- **Um sistema, várias portas.** As filas que um SDK ou um client de RabbitMQ cria aparecem no `taba-cli`, na interface de terminal, nas métricas e nos conectores nativos, então dá para migrar um serviço de cada vez.

Amazon SQS, Amazon SNS e RabbitMQ são marcas dos seus donos; o Taba não tem vínculo com eles.

## Por que o Taba

**Rápido por padrão.** As mensagens são gravadas e servidas da **memória**, replicadas entre os nós; o disco só entra quando a memória enche. O consumidor lê o que já está na RAM, sem tuning e sem configuração extra. A memória não é dividida igualmente: os tópicos mais lidos mantêm mais mensagens quentes.

**Custo de operação baixo.**
- **Nada cobrado por mensagem:** você paga as máquinas, e só.
- **Pouco para rodar:** sem cluster de brokers, sem coordenador (ZooKeeper, etcd), sem banco de dados externo. Cada nó usa cerca de **35 MiB de RAM** atendendo a carga de demonstração mostrada abaixo.
- **Ninguém rebalanceia à mão:** aumente ou diminua o cluster e ele move os blocos dos tópicos entre os nós sozinho, sem parar. Na redução, o nó que sai faz o drain antes, um nó de cada vez.
- **Backup quase sem custo de S3:** uma mensagem consumida antes de a janela do backup fechar (60 s por padrão) **nunca vai para o S3**, então o tráfego rápido quase não gera requisições ao bucket. O que fica é enviado em segmentos.

**Confiável.**
- Uma escrita só é confirmada depois que um **quorum** de nós a guarda em memória.
- Os nós **se monitoram** e excluem por votação o que falha; ele **volta sozinho** quando se recupera.
- O **backup no S3 nunca atrasa uma escrita** e permite que um cluster inteiro que caiu **se restaure sozinho** ao subir (só a última janela do backup fica em risco).
- Toda versão é validada de ponta a ponta pelo pipeline de release antes de ser publicada: um cluster de três nós com nós caindo, fazendo drain e voltando, **sem perda de mensagens confirmadas**, mais backup e restauração no S3 ([docker/validate.sh](docker/validate.sh)).

## Desempenho

O Taba (streams, pelo gateway Kafka) contra o Kafka 3.8 e o RabbitMQ 3.13, medidos com o [OpenMessaging Benchmark](https://github.com/openmessaging/benchmark): um nó com 4 núcleos e 3 GB, os mesmos limites para todos, mensagens de 1 KB.

![Taba, Kafka e RabbitMQ em um nó. Vazão máxima: 141 mil, 182 mil e 13,9 mil mensagens por segundo. A 10.000 mensagens por segundo: latência (p50) 1 ms, 2 ms e 612 ms; CPU 0,43, 1,48 e 2,50 núcleos; memória máxima 135 MB, 1.323 MB e 958 MB. Memória parado: 22 MB, 271 MB e 199 MB. Subida de um nó: 3 s, 19 s e 13 s. Destaques: 3 a 6 vezes menos CPU, 7 a 10 vezes menos memória no pico, 3 s para subir um nó, 10 vezes a vazão do RabbitMQ](doc/diagrams/img/pt-BR/bench-overview.svg)

Rodada num notebook, com os mesmos limites para todos: indica a ordem de grandeza. [Números completos, limitações e como reproduzir →](doc/pt-BR/38-benchmarks.md#resultados)

## Veja funcionando

A interface de terminal do `taba-cli` (`taba-cli tui`) no cluster do Compose, sob uma carga de demonstração ([doc/diagrams/scripts/capture-tui.sh](doc/diagrams/scripts/capture-tui.sh)):

| Saúde do cluster | Tópicos, com os gráficos da fila selecionada |
|---|---|
| ![Aba Cluster: condições, os nós e os gráficos do nó selecionado](doc/diagrams/img/pt-BR/tui-cluster.png) | ![Aba Tópicos: filas, um distribuidor e uma fila FIFO, com profundidade e taxas de publicação e consumo](doc/diagrams/img/pt-BR/tui-topics.png) |
| **Fluxo de publicação e consumo de uma fila** | **Um nó em detalhe, com o seu backup no S3** |
| ![Gráfico de fluxo da fila orders: mensagens que entram, saem e são confirmadas por segundo](doc/diagrams/img/pt-BR/tui-queue-chart.png) | ![Detalhe do nó: armazenamento, sinais de quorum e canais e o estado do backup no S3](doc/diagrams/img/pt-BR/tui-node.png) |
| **Um stream navegado como numa interface do Kafka: do mais novo, ao vivo, com um grupo de consumidores como referência** | **As partições de um stream e o atraso de cada grupo de consumidores** |
| ![Mensagens do stream clicks: as partições com o atraso do grupo analytics, os registros do mais novo ao mais antigo com a hora em que foram publicados, a chave e os cabeçalhos, e pendente no que o grupo ainda não processou](doc/diagrams/img/pt-BR/tui-stream.png) | ![Partições do stream clicks: primário, réplicas, primeiro e último offset de cada partição, e o atraso total e o offset confirmado de cada grupo de consumidores](doc/diagrams/img/pt-BR/tui-stream-partitions.png) |
| **O atraso dos grupos de consumidores ao longo do tempo** | **Os gateways (SQS, SNS, AMQP, Kafka) de cada nó** |
| ![Gráfico do atraso dos grupos de consumidores do stream clicks nos últimos cinco minutos](doc/diagrams/img/pt-BR/tui-stream-charts.png) | ![Aba Gateways: por nó e protocolo, o estado, a porta, as conexões, as requisições e os erros](doc/diagrams/img/pt-BR/tui-gateways.png) |
| **As transações do cluster: nativas, RabbitMQ e Kafka** | **Uma transação montada à mão, antes de confirmar** |
| ![Aba Transações: confirmadas e abortadas, o gráfico por segundo e as últimas transações](doc/diagrams/img/pt-BR/tui-transactions.png) | ![Revisão de uma transação: a mensagem para dar ack e as publicações](doc/diagrams/img/pt-BR/tui-transaction-review.png) |

Tudo o que a interface faz também pode ser feito com comandos de uma linha ([doc/pt-BR/20b-cli-ui.md](doc/pt-BR/20b-cli-ui.md)).

## Experimente em um minuto

Com Docker, um cluster de três nós (atrás de um HAProxy de exemplo) sobe com um comando. Um contêiner de inicialização cria o certificado do cluster e o token raiz, o primeiro nó forma o cluster e os outros dois entram:

```bash
docker compose up -d              # três nós "healthy" em cerca de um minuto (imagens públicas do Docker Hub)
```

Para construir as imagens a partir deste repositório (desenvolvimento): `docker compose -f docker-compose.yml -f docker-compose.dev.yml up --build -d`.

Depois, com o [`taba-cli`](doc/pt-BR/20-cli.md), que já vem no Compose apontado para o cluster (e com o token raiz):

```bash
docker compose run --rm taba-cli cluster status -o table             # os três nós, sem condições
docker compose run --rm taba-cli topic create orders --type queue
echo '{"order": 9001}' | docker compose run --rm -T taba-cli publish orders --stdin
docker compose run --rm taba-cli consume orders --wait 5 --ack      # recebe e confirma
```


A API de cliente também está em `http://localhost:8080` para qualquer cliente HTTP (com `Authorization: Bearer <token raiz>`; o token está no volume `secrets`: `docker compose run --rm --entrypoint cat taba-cli /secrets/root-token`; no Git Bash do Windows, prefixe o comando com `MSYS_NO_PATHCONV=1`). O Compose já sobe o backup no S3, num SeaweedFS ao lado do cluster. `docker compose down -v` apaga tudo. O HAProxy é só um exemplo: qualquer balanceador serve. Para um único nó, sem cluster, veja [Desenvolva em um nó](#desenvolva-em-um-nó).

**Quer um cluster já populado para testar?** O `docker/seed-demo.sh` apaga tudo, sobe o cluster, cria um **token `admin`** local (`local-admin`, o jeito certo de usar o Taba: o token raiz só serve para criá-lo e não é usado fora dos contêineres) e o grava em `docker/.local/admin-token` (ignorado pelo git), aponta o perfil `local_admin` do `taba-cli` instalado na sua máquina para `http://localhost:8080` e esse token (atualiza o perfil se existir, senão o cria como padrão; `--no-profile` pula essa parte) e enche o cluster de filas (equilibradas, barulhenta e FIFO) e distribuidores, com 100.000 mensagens cada. Depois, `taba-cli topic list` já funciona. Detalhes em [Dados de demonstração](doc/pt-BR/25-testes.md#dados-de-demonstração-dockerseed-demosh).

> **Cuidado em produção:** pare e atualize os nós **um de cada vez** (`docker compose stop` envia `SIGTERM`, que dispara um *drain* ordenado). Perder **dois nós seguidos** trava um cluster de 3 nós. Parar **todos** os nós de uma vez perde as mensagens e os tópicos, a não ser que o backup no S3 esteja ligado: aí o cluster se restaura sozinho ao subir, menos a última janela do backup. Veja o [guia de operação](doc/pt-BR/23-operacao.md).

## Taba × as alternativas

Sistemas da mesma classe, os brokers de mensagens (os streams são [outro trabalho](#filas-e-streams)):

| | **Taba** | SQS + SNS | RabbitMQ | NATS JetStream |
|---|---|---|---|---|
| **Onde roda** | Em qualquer lugar: máquina, VM, Docker, Kubernetes | Só na AWS | Onde você hospedar, ou como serviço gerenciado | Onde você hospedar, ou como serviço gerenciado |
| **O que operar** | A mesma imagem em 3 nós (1 para desenvolvimento) | Nada (gerenciado) | Um broker (mais nós para alta disponibilidade) | Um servidor (3 ou mais para streams replicados) |
| **Fila e pub/sub** | Na mesma API HTTP | Dois serviços separados | Filas e exchanges | Subjects, streams e consumers |
| **Protocolos que o seu código já fala** | HTTP, **SQS e SNS** (AWS SDK), **AMQP 0-9-1** (clients de RabbitMQ) e **Kafka** | SQS e SNS | AMQP 0-9-1, e outros por plugin (MQTT, STOMP, AMQP 1.0) | NATS, e MQTT |
| **Trabalho por mensagem** | Ack, reentrega, dead-letter e expiração por mensagem, no broker | Por mensagem, no serviço | Ack, reentrega e dead-letter por mensagem, no broker | Ack e reentrega por mensagem; sem fila de mensagens mortas (um aviso quando as tentativas acabam) |
| **Alta disponibilidade** | Embutida: replicação por quorum, votação e volta automática | Gerenciada pela AWS | Quorum queues num cluster | Streams replicados por Raft |
| **Escala** | Adicione ou retire um nó: ele se rebalanceia sozinho | Automática (gerenciada) | Nós do cluster; líderes das filas rebalanceados por comando | Servidores no cluster; streams posicionados na criação e movidos por comando |
| **Backup** | Contínuo no S3, restaurado ao subir | Gerenciado pela AWS | Exportação de definições; mensagens com ferramentas externas | Snapshots dos streams por comando |
| **Desenvolvimento local** | A mesma imagem da produção | Um emulador (LocalStack) ou uma conta AWS | O mesmo software | O mesmo software |
| **Cobrança** | Sem cobrança por mensagem: só infraestrutura | Por requisição | Infraestrutura, ou um plano gerenciado | Infraestrutura, ou um plano gerenciado |

## Perguntas frequentes

**O Taba é um servidor único?** Não. É um cluster de nós idênticos, sem coordenador. Três nós são o mínimo recomendado para produção; um nó é o perfil de um nó, para desenvolvimento.

**Ele escala horizontalmente?** Sim. Os tópicos são divididos em blocos num anel de hash consistente; um nó novo assume a sua parte e um nó que sai entrega a sua parte antes. No Kubernetes, o chart pode escalar com KEDA.

**O que acontece se um nó cair?** Os outros detectam, o excluem por votação e continuam atendendo pelas réplicas. Quando ele volta, é readmitido e sincronizado. Com 3 nós, o cluster sobrevive a um nó de cada vez.

**Ele suporta S3?** Sim, como backup contínuo de mensagens, tópicos e tokens em qualquer S3 que respeite escritas condicionais (AWS S3, SeaweedFS, MinIO, Ceph). O Compose já sobe com ele ligado, num SeaweedFS. Detalhes em [doc/pt-BR/33-backup-s3.md](doc/pt-BR/33-backup-s3.md).

**Tem Helm chart?** Sim: `oci://ghcr.io/rafaelpontani/charts/taba`, com backup no S3, Ingress, Prometheus, OpenTelemetry e autoscaling com KEDA como opções ([Rode no Kubernetes](#rode-no-kubernetes-helm)).

**Tem interface de usuário?** Sim, no terminal: `taba-cli tui` ([Veja funcionando](#veja-funcionando)). Não há painel web; para gráficos de longo prazo, use as métricas do Prometheus.

**Minha aplicação que usa o Amazon SQS ou SNS pode usar o Taba?** Pode, com o gateway do nó: você troca o endpoint do SDK e mantém o código ([como, com exemplos em seis linguagens](#use-o-aws-sdk-sem-mudar-o-seu-código)). Cobre o SQS (padrão e FIFO) e tópicos do SNS que publicam nessas filas; o que não é coberto está listado ali.

**Minha aplicação que usa RabbitMQ pode usar o Taba?** Sim, com o gateway AMQP 0-9-1 do nó: você aponta a URI de conexão para o Taba, com um token do Taba como senha, e mantém o código ([como, com exemplos em seis linguagens](#use-um-client-de-rabbitmq-amqp-0-9-1)). Ele cobre filas de trabalho, exchanges `direct`, `fanout`, `topic` e `headers`, publisher confirms, dead-letter e TTL. Uma fila do Taba não mantém a ordem de uma fila do RabbitMQ, e prioridades são recusadas; as transações de um canal (`tx.select`) funcionam; as filas stream são streams do Taba com uma partição. O `taba gateway check-amqp` avisa antes de você migrar.

**Minha aplicação que usa Kafka pode usar o Taba?** Sim, com o gateway Kafka do nó, sobre os tópicos stream: você aponta o `bootstrap.servers` para o Taba, com um token do Taba como senha do SASL/PLAIN ([como, com exemplos](#use-um-client-do-kafka)). O produtor transacional e o `read_committed` funcionam ([doc 55](doc/pt-BR/55-transacoes.md)); o que é atendido está no [doc 39](doc/pt-BR/39-gateway.md#kafka).

**Está em produção?** Sim. Toda versão é publicada no Docker Hub, GHCR, crates.io, nuget.org, npm, PyPI, RubyGems, Maven Central, Go module proxy, registries do Terraform e do OpenTofu e GitHub Releases ([pacotes oficiais](#pacotes-oficiais)), assinada e com proveniência ([Verificando um release](#verificando-um-release)).

## Limites

O que limita um cluster Taba é o hardware que você dá a ele, não um número fixo:

- **Quantos nós:** o código não tem máximo. Cada nó assume uma parte do anel de hash (128 posições virtuais por nó). Os testes automatizados rodam clusters de até 5 nós, e todo candidato a release é validado de ponta a ponta no Compose.
- **Quanto dado:** cada mensagem fica em 3 nós (`replication.factor`), então o cluster guarda cerca da soma da memória e do disco dos nós dividida por 3. A memória pode ter um teto por nó (`memory.limit`); acima dele, as mensagens transbordam para o disco local.
- **Tamanho da mensagem:** 5 MB por padrão, configurável por tópico.
- **Mínimo para produção:** 3 nós. Perder **dois nós seguidos** num cluster de 3 nós trava o cluster (não há quorum), e os nós devem ser parados e atualizados **um de cada vez**.

O que o Taba não faz:

- **Não fala todo protocolo:** o Taba fala HTTP, **SQS e SNS** ([abaixo](#use-o-aws-sdk-sem-mudar-o-seu-código)), **AMQP 0-9-1** ([abaixo](#use-um-client-de-rabbitmq-amqp-0-9-1)) e **Kafka** ([abaixo](#use-um-client-do-kafka)), cada gateway com os seus limites. MQTT, STOMP, AMQP 1.0 e o protocolo RabbitMQ Stream não são atendidos.
- **Não é uma plataforma de processamento de streams:** os streams guardam e releem registros ([Filas e streams](#filas-e-streams)), mas não há processamento dos registros no servidor.
- **Fora do escopo por enquanto:** interface web, autenticação avançada (OAuth/OIDC) e multirregião.
- **Ainda por vir:** o conector PHP no Packagist (hoje o pacote dele vai anexado a cada [Release](https://github.com/rafaelpontani/taba/releases)). Veja o [roadmap](doc/pt-BR/32-roadmap.md) e os [problemas conhecidos](doc/pt-BR/36-problemas-conhecidos.md).

## Desenvolva em um nó

Para desenvolver, um contêiner basta (um cluster de um nó, dados dentro do contêiner, **sem autenticação e sem token raiz**, então nunca deve ficar exposto numa rede):

```bash
docker run -d --name taba-dev -p 8080:8080 -e TABA_REPLICATION_FACTOR=1 rafaelpontani/taba

# o taba-cli (Linux, macOS, Git Bash; no PowerShell: scripts/install-cli.ps1). Por padrão usa http://127.0.0.1:8080 sem token
curl -fsSL https://raw.githubusercontent.com/rafaelpontani/taba/main/scripts/install-cli.sh | sh

taba-cli topic create orders --type queue
echo '{"order": 9001}' | taba-cli publish orders --stdin
taba-cli consume orders --wait 5 --ack
docker rm -f taba-dev                  # apaga o nó e os dados
```

O [`scripts/install-cli.sh`](scripts/install-cli.sh) baixa o binário da última Release final para o seu sistema (Linux, macOS ou Windows, x64 ou arm64), confere o SHA256 contra o `SHA256SUMS` e o coloca em `~/.local/bin` (no Debian, Ubuntu, Fedora, RHEL e parecidos ele instala o `.deb` ou o `.rpm` com `sudo`; `TABA_CLI_PACKAGE=0` fica com o binário); o [`scripts/install-cli.ps1`](scripts/install-cli.ps1) faz isso no PowerShell, com um `.msi` para o seu usuário (sem administrador) que o inclui no PATH (`TABA_CLI_VERSION=0.1.1` escolhe a versão, `TABA_CLI_DIR=/usr/local/bin` a pasta). Depois, `taba-cli upgrade` traz a última versão ([como](doc/pt-BR/20-cli.md#instalar-e-atualizar)). Sem instalar nada, a imagem também serve: `docker run --rm -e TABA_CLI_URL=http://host.docker.internal:8080 rafaelpontani/taba-cli topic list`. Tokens (raiz e `admin`) só existem com autenticação, ou seja, no cluster: o Compose acima ou o [Helm](#rode-no-kubernetes-helm) abaixo.

## Rode no Kubernetes (Helm)

O chart Helm está em [deploy/helm/taba/](deploy/helm/taba/). Precisa de Kubernetes 1.27+ e de uma `StorageClass` padrão.

```bash
# um cluster de 3 nós (o certificado do cluster e o token raiz são gerados uma vez, num Secret)
helm install taba oci://ghcr.io/rafaelpontani/charts/taba -n taba --create-namespace
# ou, de um clone deste repositório: helm install taba deploy/helm/taba -n taba --create-namespace
helm test taba -n taba
kubectl -n taba get secret taba-secrets -o jsonpath='{.data.root-token}' | base64 -d     # o token raiz
kubectl -n taba port-forward svc/taba 8080:8080                                          # a API em http://localhost:8080
```

Configurações comuns (todas opcionais, combine como precisar):

```bash
# um único nó para desenvolvimento (replication.factor=1: sem autenticação, sem TLS de cluster)
helm install taba deploy/helm/taba -n taba --create-namespace --set config.replication.factor=1

# expor a API por um Ingress (use qualquer controlador de Ingress mantido)
helm upgrade --install taba deploy/helm/taba -n taba \
  --set ingress.enabled=true --set ingress.className=nginx --set 'ingress.hosts[0].host=taba.example.com' \
  --set 'ingress.hosts[0].paths[0].path=/' --set 'ingress.hosts[0].paths[0].pathType=Prefix'

# backup em S3: um SeaweedFS embutido (para testes) ou o seu bucket (AWS, Ceph, ...)
helm upgrade --install taba deploy/helm/taba -n taba --set seaweedfs.enabled=true
helm upgrade --install taba deploy/helm/taba -n taba --set backup.s3.bucket=meu-bucket --set backup.s3.region=us-east-1

# métricas: um ServiceMonitor, um Prometheus ou um Telegraf próprios, ou push OTLP
helm upgrade --install taba deploy/helm/taba -n taba --set collector.type=prometheus
helm upgrade --install taba deploy/helm/taba -n taba --set otel.endpoint=http://otel-collector:4317

# autoscaling com KEDA (precisa do KEDA e de um Prometheus; nunca abaixo de 3 nós, reduz um nó de cada vez)
helm upgrade --install taba deploy/helm/taba -n taba \
  --set autoscaling.enabled=true --set autoscaling.prometheus.serverAddress=http://prometheus:9090
```

Para obter o token raiz e criar um token `admin` com o `taba-cli` (sem instalar nada: ele roda como um pod descartável):

```bash
ROOT=$(kubectl -n taba get secret taba-secrets -o jsonpath='{.data.root-token}' | base64 -d | tr -d '\n')

kubectl -n taba run taba-cli --rm -i --restart=Never --image=rafaelpontani/taba-cli:latest \
  --env TABA_CLI_URL=http://taba:8080 --env TABA_CLI_TOKEN="$ROOT" \
  -- token create --name ci-admin --permission admin --token-only
# imprime tb_<id>.<segredo>: o segredo aparece uma única vez, guarde-o (o cluster guarda só o hash)
```

Só o token raiz cria, altera ou revoga tokens `admin` e para o cluster; guarde-o num cofre e use o `admin` (ou um mais restrito, como `--permission publish,consume --prefix pedidos-`) no dia a dia. Mais em [doc/pt-BR/20-cli.md](doc/pt-BR/20-cli.md) e [doc/pt-BR/14-seguranca.md](doc/pt-BR/14-seguranca.md).

Qualquer parâmetro do nó vai em `config`, num arquivo de values (por exemplo `config.message.max-bytes`). Todos os values, o que o chart cria, as validações que ele faz e as regras de segurança do autoscaling estão em [doc/pt-BR/34-chart-helm.md](doc/pt-BR/34-chart-helm.md) (em inglês: [doc/en-US/34-helm-chart.md](doc/en-US/34-helm-chart.md)); os modos de operação, cada um com seus testes em bash, estão em [doc/pt-BR/35-chart-helm-casos-de-uso.md](doc/pt-BR/35-chart-helm-casos-de-uso.md).

## A API em quatro chamadas

Tudo é HTTP. O contrato formal é o documento OpenAPI [openapi/client.json](openapi/client.json), gerado das rotas e navegável no [site](https://rafaelpontani.github.io/taba/pt-BR/api/client); as chamadas abaixo estão descritas na [referência da API de cliente](doc/pt-BR/16-api-cliente.md).

| O que você quer | Chamada |
|---|---|
| Criar um tópico (Fila, Distribuidor ou Stream) | `POST /topics` |
| Publicar uma mensagem | `POST /topics/{topic}/messages` |
| Receber mensagens (long polling de até 20 s) | `GET /topics/{topic}/messages` |
| Confirmar o consumo (ack) | `DELETE /topics/{topic}/messages/{id}` |

Se o consumidor não confirmar a tempo, a mensagem volta a ficar disponível e é entregue de novo, como no SQS (a invisibilidade padrão é 120 s e pode ser ajustada).

## Conectores

A API é HTTP, então qualquer linguagem já fala com o Taba pelo cliente HTTP que tem. Além disso, o projeto oferece **conectores fáceis de usar** para as principais linguagens, para publicar e consumir mensagens em poucas linhas. Eles não têm dependências externas e rodam em versões antigas, de até 15 anos, desde que a plataforma fale **TLS 1.2 ou superior** (veja a [versão base](doc/pt-BR/21-conectores.md) de cada um):

| Linguagem | Pasta | Versão base | Estado | Exemplo de uso |
|---|---|---|---|---|
| Java | `connectors/java/` | Java 11 | [pronto](connectors/java/README.md) (nove operações bloqueantes e com `CompletableFuture`, `subscribe`) | [README](connectors/java/README.md) |
| C# | `connectors/csharp/` | .NET Framework 4.6.1 e .NET 5, 6, 8 e 10 | [pronto](connectors/csharp/README.md) (nove operações assíncronas e síncronas, `subscribe`) | [README](connectors/csharp/README.md) |
| Python | `connectors/python/` | 3.9 | [pronto](connectors/python/README.md) (clientes síncrono e `asyncio`, `subscribe`) | [README](connectors/python/README.md) |
| PHP | `connectors/php/` | 5.6 | [pronto](connectors/php/README.md) (nove operações, `subscribe`, consumo com handler; uma thread só, então sem renovação automática da invisibilidade) | [README](connectors/php/README.md) |
| Ruby | `connectors/ruby/` | 2.1 | [pronto](connectors/ruby/README.md) (nove operações, blocos, `subscribe`, `CancelToken`) | [README](connectors/ruby/README.md) |
| Node.js | `connectors/node/` | 18 | [pronto](connectors/node/README.md) (nove operações com `Promise`, `subscribe`, tipos incluídos) | [README](connectors/node/README.md) |
| Go | `connectors/go/` | 1.7 | [pronto](connectors/go/README.md) (nove operações com `context.Context`, `Subscribe`) | [README](connectors/go/README.md) |
| Rust | `connectors/rust/client/` | 1.70 | síncrono pronto ([README](connectors/rust/client/README.md)) | [exemplo](connectors/rust/client/README.md) |

Os oito conectores prontos (Java, C#, Python, PHP, Ruby, Node.js, Go e Rust) têm as mesmas operações, os mesmos padrões e os mesmos erros: os [testes de contrato](connectors/contract/README.md) passam um mesmo cenário por cada um deles contra um nó de verdade, cada um no runtime mais antigo que suporta, e depois fazem um ler as mensagens dos outros (a única diferença é o PHP: roda numa thread só, então não renova a invisibilidade enquanto o handler roda). Publicar e consumir com ack automático (a mensagem só é apagada se o handler não falhar):

```java
// Java
try (TabaClient client = new TabaClient(TabaConfig.of("http://localhost:8080").token(token))) {
    client.publishText("orders", "hello");
    client.consume("orders", new ConsumeOptions().waitTime(20), ctx -> System.out.println(ctx.getMessage().getBodyText()));
}
```

```csharp
// C#
using (var client = new TabaClient(new TabaConfig("http://localhost:8080") { Token = token }))
{
    await client.PublishJsonAsync("orders", new { order = 9001 });
    await client.ConsumeAsync<Order>("orders", async ctx => await ProcessAsync(ctx.Body));
}
```

```python
# Python
with Client("http://localhost:8080", token=token) as client:
    client.publish_json("orders", {"order": 9001})
    client.consume_with("orders", lambda ctx: print(ctx.message.body_text), wait_time=20)
```

```js
// Node.js
const client = new TabaClient({ baseUrl: 'http://localhost:8080', token });
await client.publishJson('orders', { order: 9001 });
await client.consumeWith('orders', { waitTime: 20 }, async ({ message }) => console.log(message.bodyText));
```

```go
// Go
client, _ := taba.NewClient(taba.Config{BaseURL: "http://localhost:8080", Token: token})
client.PublishJSON(ctx, "orders", map[string]int{"order": 9001})
client.ConsumeWith(ctx, "orders", &taba.ConsumeOptions{WaitTime: taba.Int(20)}, func(c *taba.MessageContext) error {
    fmt.Println(c.Message.BodyText())
    return nil // a mensagem é apagada; devolver um erro a mantém
})
```

```php
// PHP
$client = new TabaClient(new TabaConfig('http://localhost:8080', $token));
$client->publishJson('orders', array('order' => 9001));
$client->consumeWith('orders', function ($context) { echo $context->message->bodyText(); }, array('waitTime' => 20));
```

```ruby
# Ruby
client = Taba::Client.new('http://localhost:8080', token: token)
client.publish_json('orders', order: 9001)
client.consume_with('orders', wait_time: 20) { |context| puts context.message.body_text }
```

```rust
// Rust (feature "serde")
client.publish_object("orders", &Order { number: 9001 })?;
client.consume_typed::<Order, _>("orders", &ConsumeOptions::default(), |d| {
    process_order(&d.body)?;
    Ok(())
})?;
```

Cada um também tem `subscribe` (o laço de consumo inteiro, até ser cancelado) e chamadas em lote (`publishBatch`, `ackBatch`, `changeVisibilityBatch`); veja o README de cada um.

O `taba-cli`, a linha de comando de cliente ([connectors/rust/cli](connectors/rust/cli/README.md)), está pronto e é o caminho mais curto para experimentar um cluster.

**Driver do OpenMessaging Benchmark.** O [`connectors/omb`](connectors/omb/README.md) é um driver para o [OpenMessaging Benchmark](https://github.com/openmessaging/benchmark), escrito sobre o conector Java, para medir o Taba com a mesma ferramenta e as mesmas cargas do RabbitMQ e do NATS. É ele que o [benchmark](#desempenho) usa.

**Provider Terraform e OpenTofu.** O [`connectors/terraform`](connectors/terraform/README.md) gerencia filas, distribuidores e tokens de acesso como código (`rafaelpontani/taba`), com `plan`, detecção de desvio, `import`, uma proteção contra remover uma fila que ainda tem mensagens (`force_destroy`) e um `create_or_update` opcional que adota o que já existe. Está no [Terraform Registry](https://registry.terraform.io/providers/rafaelpontani/taba) e no [OpenTofu Registry](https://search.opentofu.org/provider/rafaelpontani/taba) ([documentação](https://registry.terraform.io/providers/rafaelpontani/taba/latest/docs)), e os zips dele também vêm em cada [Release](https://github.com/rafaelpontani/taba/releases) ([o guia](doc/pt-BR/40-terraform.md)).

```hcl
terraform {
  required_providers {
    taba = { source = "rafaelpontani/taba" }
  }
}

provider "taba" {
  endpoint = "https://taba.example.com:8080" # ou TABA_URL
  token    = var.taba_token                  # ou TABA_TOKEN
}

resource "taba_queue" "orders" {
  name           = "orders"
  ttl            = 86400
  max_deliveries = 5
}

resource "taba_token" "orders_app" {
  name           = "orders-app"
  permissions    = ["publish", "consume"]
  topic_prefixes = ["orders"]
  lifecycle { create_before_destroy = true }
}
```

**Provider Pulumi.** O [`connectors/pulumi`](connectors/pulumi/README.md) é o mesmo provider para o Pulumi, com SDKs para TypeScript/JavaScript, Python, .NET e Go (`pulumi-taba`, `pulumi-taba`, `Taba.Pulumi` e um módulo Go): filas, distribuidores e tokens de acesso como código, com `preview`, detecção de desvio, import e o mesmo `forceDestroy` e `createOrUpdate`. É publicado no npm, PyPI, nuget.org e Go module proxy e empacotado em cada [Release](https://github.com/rafaelpontani/taba/releases) ([o guia](doc/pt-BR/41-pulumi.md)).

As outras linguagens (C e C++ ficam adiados, sem data) usam o próprio cliente HTTP. O desenho está no [guia dos conectores](doc/pt-BR/21-conectores.md).

## Use o AWS SDK sem mudar o seu código

Uma aplicação que já envia para o **Amazon SQS** ou publica em tópicos do **Amazon SNS** que alimentam filas SQS pode rodar no Taba **mudando só o endpoint**. O nó tem um gateway que fala os protocolos do SQS e do SNS (JSON e Query, SigV4) e transforma cada chamada numa chamada da API de cliente; então as filas são filas comuns do Taba: replicadas por quórum, com backup no S3 e acessíveis também pela API nativa e pelos conectores. Ele faz parte do nó e da imagem, vem **desligado por padrão**, e o SQS e o SNS são atendidos em **uma porta só**, a `9324`.

**Vantagens**
- **Sem mudar código, sem cliente novo:** o SDK que você já usa (C#, Java, Rust, Go, Python, Node.js, nas versões atuais e nas antigas) continua funcionando. Os mesmos cenários rodam com o SDK nativo de cada linguagem nos [testes de contrato do gateway](connectors/gateway-contract/README.md), e também no ElasticMQ e no moto, para mostrar que os testes estão certos.
- **Saia da AWS sem reescrever:** sem cobrança por requisição, e as mesmas filas rodam na sua máquina, numa VM ou no Kubernetes. O desenvolvimento local usa a mesma imagem da produção, sem emulador.
- **Nada a mais para operar:** o gateway está dentro de cada nó. Não há serviço extra nem estado próprio, e qualquer nó atende qualquer chamada.
- **Um sistema, duas portas:** uma mensagem enviada pelo SDK é lida por um conector nativo, e o contrário também. Há filas padrão e **FIFO**, atraso, dead-letter, atributos de mensagem, long polling e os códigos de erro da AWS ([a lista completa](doc/pt-BR/39-gateway.md)).

**Limitações** (cada uma é um erro explícito, nunca ignorada em silêncio; todas no [doc 39](doc/pt-BR/39-gateway.md))
- Só SQS e SNS. O SNS entrega **só para filas SQS**: sem assinantes HTTP, e-mail, SMS ou Lambda.
- `RawMessageDelivery=true` e `FilterPolicy` numa assinatura são **recusados**, **tópicos** FIFO são recusados, e um tópico tem no máximo 20 assinaturas. A notificação não é assinada, então uma aplicação que verifica a assinatura do SNS falha.
- Um tópico e uma fila não podem ter o mesmo nome.
- As chaves de acesso são estáticas e ficam num arquivo (`gateway.aws.credentials-file`); credenciais temporárias de um papel IAM não são aceitas.
- Sair da AWS é ficar sem IAM, KMS e CloudWatch: a política da fila e os atributos de criptografia são aceitos e ignorados.

### Rode

Com o [cluster do Docker Compose](#experimente-em-um-minuto) o gateway já vem **ligado** (SQS e SNS em `localhost:9324`), com uma chave de acesso de demonstração que você usa na hora:

```bash
docker compose up -d
export AWS_ENDPOINT_URL_SQS=http://localhost:9324 AWS_ENDPOINT_URL_SNS=http://localhost:9324
export AWS_ACCESS_KEY_ID=taba AWS_SECRET_ACCESS_KEY=taba-secret AWS_REGION=us-east-1
```

Essa chave age com o token raiz e serve só para experimentar o Taba (veja [as chaves de acesso](doc/pt-BR/39-gateway.md#as-chaves-de-acesso)). Ou um nó para desenvolvimento (sem autenticação, então qualquer chave de acesso é aceita; nunca deve ficar numa rede):

```bash
docker run -d --name taba-dev -p 8080:8080 -p 9324:9324 \
  -e TABA_REPLICATION_FACTOR=1 -e TABA_GATEWAY_SQS_ENABLED=true -e TABA_GATEWAY_SNS_ENABLED=true \
  rafaelpontani/taba
```

Aponte o SDK para ele. Os SDKs atuais leem o endpoint do ambiente, então **o código não muda em nada**:

```bash
export AWS_ENDPOINT_URL_SQS=http://localhost:9324
export AWS_ENDPOINT_URL_SNS=http://localhost:9324
export AWS_ACCESS_KEY_ID=test AWS_SECRET_ACCESS_KEY=test AWS_REGION=us-east-1   # qualquer valor enquanto a autenticação está desligada
```

As versões antigas dos SDKs (anteriores à variável de endpoint) recebem o endereço no código, como em todos os exemplos abaixo. Num cluster a autenticação está ligada: cada aplicação recebe uma chave de acesso ligada a um token do Taba (suas permissões e prefixos de tópico) num arquivo de credenciais montado nos nós. Com o [chart Helm](#rode-no-kubernetes-helm): `kubectl create secret generic aws-keys --from-file=credentials.json` e `helm install taba oci://ghcr.io/rafaelpontani/charts/taba --set gateway.sqs.enabled=true --set gateway.sns.enabled=true --set gateway.credentialsSecret.name=aws-keys --set gateway.sqs.publicUrl=https://queues.example.com`. O formato do arquivo, as permissões e as configurações estão no [guia do gateway](doc/pt-BR/39-gateway.md) e na [configuração](doc/pt-BR/22-configuracao.md).

### Conecte

Em todos os exemplos a fila se chama `orders`: é o nome da fila SQS e também o nome do tópico (fila) do Taba, então `taba-cli consume orders` lê as mesmas mensagens. O SQS não usa o nome nas chamadas de mensagem, e sim a **URL da fila** (`QueueUrl`). Você a obtém pelo nome: `CreateQueue` (cria a fila ou devolve a que já existe) ou `GetQueueUrl` devolvem `http://localhost:9324/000000000000/orders`, e é essa URL que vai em `SendMessage`, `ReceiveMessage` e `DeleteMessage`. A `QueueArn` (`arn:aws:sqs:us-east-1:000000000000:orders`) é a identificação da fila que o SNS usa na assinatura.

```python
# Python (boto3): criar uma fila, enviar, receber e apagar
import boto3

sqs = boto3.client("sqs", region_name="us-east-1", endpoint_url="http://localhost:9324")
url = sqs.create_queue(QueueName="orders")["QueueUrl"]   # CreateQueue recebe o NOME e devolve a URL; as outras chamadas usam a URL
sqs.send_message(QueueUrl=url, MessageBody='{"order": 9001}')
for m in sqs.receive_message(QueueUrl=url, WaitTimeSeconds=5).get("Messages", []):
    print(m["Body"])
    sqs.delete_message(QueueUrl=url, ReceiptHandle=m["ReceiptHandle"])
```

O SNS publicando na mesma fila:

```python
sns = boto3.client("sns", region_name="us-east-1", endpoint_url="http://localhost:9324")
topic = sns.create_topic(Name="events")["TopicArn"]
queue_arn = sqs.get_queue_attributes(QueueUrl=url, AttributeNames=["QueueArn"])["Attributes"]["QueueArn"]   # arn:aws:sqs:us-east-1:000000000000:orders
sns.subscribe(TopicArn=topic, Protocol="sqs", Endpoint=queue_arn)   # a fila "orders" passa a receber toda publicação
sns.publish(TopicArn=topic, Message="hello", Subject="greeting")
```

```js
// Node.js (AWS SDK v3)
import { SQSClient, CreateQueueCommand, SendMessageCommand, ReceiveMessageCommand } from "@aws-sdk/client-sqs";

const sqs = new SQSClient({ region: "us-east-1", endpoint: "http://localhost:9324" });
const { QueueUrl } = await sqs.send(new CreateQueueCommand({ QueueName: "orders" }));   // o nome entra, a URL sai
await sqs.send(new SendMessageCommand({ QueueUrl, MessageBody: "hello" }));
const { Messages } = await sqs.send(new ReceiveMessageCommand({ QueueUrl, WaitTimeSeconds: 5 }));
```

```java
// Java (AWS SDK v2)
SqsClient sqs = SqsClient.builder()
    .region(Region.US_EAST_1)
    .endpointOverride(URI.create("http://localhost:9324"))
    .build();
String url = sqs.createQueue(r -> r.queueName("orders")).queueUrl();   // o nome entra, a URL sai
sqs.sendMessage(r -> r.queueUrl(url).messageBody("hello"));
```

```csharp
// C# (AWSSDK.SQS)
var sqs = new AmazonSQSClient(new AmazonSQSConfig { ServiceURL = "http://localhost:9324", AuthenticationRegion = "us-east-1" });
var url = (await sqs.CreateQueueAsync("orders")).QueueUrl;   // o nome entra, a URL sai
await sqs.SendMessageAsync(new SendMessageRequest { QueueUrl = url, MessageBody = "hello" });
```

```go
// Go (aws-sdk-go-v2)
cfg, _ := config.LoadDefaultConfig(ctx, config.WithRegion("us-east-1"))
client := sqs.NewFromConfig(cfg, func(o *sqs.Options) { o.BaseEndpoint = aws.String("http://localhost:9324") })
created, _ := client.CreateQueue(ctx, &sqs.CreateQueueInput{QueueName: aws.String("orders")})   // o nome entra, a URL sai
client.SendMessage(ctx, &sqs.SendMessageInput{QueueUrl: created.QueueUrl, MessageBody: aws.String("hello")})
```

```rust
// Rust (aws-sdk-sqs)
let shared = aws_config::defaults(BehaviorVersion::latest()).region("us-east-1").load().await;
let conf = aws_sdk_sqs::config::Builder::from(&shared).endpoint_url("http://localhost:9324").build();
let client = aws_sdk_sqs::Client::from_conf(conf);
let url = client.create_queue().queue_name("orders").send().await?.queue_url().unwrap().to_string();   // o nome entra, a URL sai
client.send_message().queue_url(&url).message_body("hello").send().await?;
```

E a mesma mensagem sem SDK nenhum, pela API nativa (o corpo de uma mensagem enviada sem atributos é guardado como veio):

```bash
taba-cli consume orders --wait 5 --ack
```

## Use um client de RabbitMQ (AMQP 0-9-1)

Uma aplicação escrita para o **RabbitMQ** pode rodar no Taba **mudando só a URI de conexão**. O nó tem um gateway que fala AMQP 0-9-1, o protocolo de todo client de RabbitMQ, e transforma cada método numa chamada à API do cliente: uma fila é uma fila do Taba, um exchange é um distribuidor, um binding é um alvo desse distribuidor. Eles são replicados por quórum, têm backup no S3 e também são acessíveis pela API nativa e pelos conectores. O gateway faz parte do nó e da imagem, **desligado por padrão** (`gateway.amqp.enabled`), na porta `5672`, e a senha é um **token do Taba**:

```
amqp://qualquer-usuario:<token do Taba>@taba.example.com:5672/
```

**Vantagens**
- **Sem mudar o código, sem client novo:** o client que você já usa continua funcionando: `RabbitMQ.Client` (C#), `amqp-client` (Java), `pika` (Python), `amqplib` (Node.js), `amqp091-go` e o antigo `streadway/amqp` (Go) e `lapin` (Rust), em versões atuais e antigas. Os mesmos cenários rodam com cada um deles contra o Taba e contra o RabbitMQ 3.13 e 4.4 nos [testes de contrato de broker](connectors/gateway-contract-broker/README.md), sem linha pulada.
- **Mais vazão na mesma máquina:** com 4 núcleos e 3 GB, uma conexão publicando com confirms chegou a **21.017 mensagens por segundo pelo Taba, contra 13.936 no RabbitMQ** com filas quorum; a 10 mil por segundo os dois acompanham, com p99 de 1,2 s contra 2,2 s ([a medição](doc/pt-BR/38-benchmarks.md#pelo-gateway-amqp)).
- **Um cluster que se cuida sozinho:** nenhum cluster Erlang para operar, nenhum líder de fila para rebalancear por comando, nenhuma fila espelhada ou quorum para ajustar. Acrescente um nó e ele assume a parte dele; retire um e ele drena antes; as mensagens vão para o S3 continuamente.
- **Filas de trabalho, pub/sub e roteamento:** o exchange padrão, exchanges `direct`, `fanout`, `topic` e `headers`, `exchange.bind`, publisher confirms, `basic.qos`, `basic.consume` e `basic.get`, `mandatory` com `basic.return`, requeue, dead-letter (`x-dead-letter-routing-key`, com o header `x-death`), `x-message-ttl`, `x-delivery-limit`, `expiration` por mensagem, e filas nomeadas pelo servidor e direct reply-to (`amq.rabbitmq.reply-to`) para RPC.
- **Saiba antes de migrar:** `taba gateway check-amqp <definicoes.json>` lê o que o seu RabbitMQ exportou (`rabbitmqctl export_definitions`) e mostra como erro o que o Taba recusaria e como aviso o que funciona diferente. Não precisa de nó.

**Limitações** (cada recusa é um erro explícito que nomeia o argumento, nunca ignorada em silêncio; todas no [doc 39](doc/pt-BR/39-gateway.md#diferenças-do-rabbitmq))
- **Uma fila do Taba não mantém a ordem de uma fila do RabbitMQ**: as mensagens se espalham pelo cluster. Uma aplicação que depende da ordem (um consumidor com `prefetch 1` é o sinal comum) processa em outra ordem, sem erro nenhum. Uma fila FIFO mantém a ordem por grupo, mas não pode ser declarada pelo AMQP.
- Prioridades (`x-max-priority`), limites de tamanho (`x-max-length`), `x-single-active-consumer`, tipos de exchange de plugin e `alternate-exchange` são **recusados**. As [filas stream](doc/pt-BR/39-gateway.md#filas-do-tipo-stream) (`x-queue-type: stream`) são atendidas, com uma partição e prefetch obrigatório.
- A dead-letter vai para uma fila pelo exchange padrão (`x-dead-letter-exchange: ""`), declarada antes da fila de origem; uma mensagem vencida é apagada, não vai para a dead-letter. O `x-message-ttl` começa em 60 s, e uma fila sem `x-delivery-limit` aceita 1000 entregas (o RabbitMQ 4 aceita 20).
- Não há usuários nem virtual hosts: a senha é um token, com as permissões e os prefixos de tópico dele, e o único vhost é `/`. Policies não são lidas: declare os argumentos.

### Rode com AMQP

Com o [cluster do Docker Compose](#experimente-em-um-minuto) o gateway **já vem ligado**, em `localhost:5672` (o HAProxy na frente dos três nós), com o token raiz como senha. Serve só para experimentar o Taba:

```bash
docker compose up -d
TOKEN=$(docker compose run --rm --entrypoint cat taba-cli /secrets/root-token)   # Git Bash: prefixe MSYS_NO_PATHCONV=1
export AMQP_URL="amqp://taba:$TOKEN@localhost:5672/"
```

Ou um nó para desenvolvimento (sem autenticação, então qualquer usuário e senha são aceitos, inclusive `guest:guest`; nunca deve ficar exposto a uma rede):

```bash
docker run -d --name taba-dev -p 8080:8080 -p 5672:5672 \
  -e TABA_REPLICATION_FACTOR=1 -e TABA_GATEWAY_AMQP_ENABLED=true \
  rafaelpontani/taba
export AMQP_URL="amqp://guest:guest@localhost:5672/"
```

Com o [chart Helm](#rode-no-kubernetes-helm), `--set gateway.amqp.enabled=true` abre a porta nos pods e cria o Service `<release>-amqp` (o AMQP é uma conexão TCP longa, então não passa pelo Ingress; `--set gateway.amqp.service.type=LoadBalancer` expõe só ele, sem a API). O melhor lugar para o TLS é o balanceador; `gateway.amqp.tls.secretName` serve AMQPS no próprio nó, na `5671`. Todas as chaves estão na [configuração](doc/pt-BR/22-configuracao.md#gateway-amqp-0-9-1) e no [chart](doc/pt-BR/34-chart-helm.md).

### Conecte um client de RabbitMQ

Em todos os exemplos a fila se chama `orders`: é o nome da fila AMQP e também o nome da fila do Taba, então `taba-cli consume orders` lê as mesmas mensagens. Uma mensagem publicada no exchange padrão sem propriedades e sem headers é guardada exatamente como foi enviada; qualquer outra guarda as propriedades e os headers num envelope que os clients AMQP recebem de volta intactos ([como](doc/pt-BR/39-gateway.md#mensagens)).

```python
# Python (pika)
import os, pika
conn = pika.BlockingConnection(pika.URLParameters(os.environ["AMQP_URL"]))
ch = conn.channel()
ch.confirm_delivery()                                        # publisher confirms: o publish volta quando o cluster guardou
ch.queue_declare(queue="orders", durable=True)
ch.basic_publish(exchange="", routing_key="orders", body=b'{"order": 9001}')
method, props, body = ch.basic_get(queue="orders")
ch.basic_ack(method.delivery_tag)

# pub/sub: um exchange fanout copia cada publicação para toda fila ligada a ele
ch.exchange_declare(exchange="events", exchange_type="fanout")
ch.queue_declare(queue="audit", durable=True)
ch.queue_bind(queue="audit", exchange="events")
ch.basic_publish(exchange="events", routing_key="", body=b"order created")
```

```javascript
// Node.js (amqplib)
import amqp from "amqplib";
const conn = await amqp.connect(process.env.AMQP_URL);
const ch = await conn.createConfirmChannel();
await ch.assertQueue("orders", { durable: true });
ch.sendToQueue("orders", Buffer.from("hello"));
await ch.waitForConfirms();
await ch.consume("orders", (m) => { console.log(m.content.toString()); ch.ack(m); });
```

```java
// Java (com.rabbitmq:amqp-client)
ConnectionFactory factory = new ConnectionFactory();
factory.setUri(System.getenv("AMQP_URL"));
try (Connection conn = factory.newConnection(); Channel ch = conn.createChannel()) {
    ch.queueDeclare("orders", true, false, false, null);
    ch.basicPublish("", "orders", null, "hello".getBytes(StandardCharsets.UTF_8));
    GetResponse m = ch.basicGet("orders", false);
    ch.basicAck(m.getEnvelope().getDeliveryTag(), false);
}
```

```csharp
// C# (RabbitMQ.Client 7)
var factory = new ConnectionFactory { Uri = new Uri(Environment.GetEnvironmentVariable("AMQP_URL")) };
await using var conn = await factory.CreateConnectionAsync();
await using var ch = await conn.CreateChannelAsync();
await ch.QueueDeclareAsync("orders", durable: true, exclusive: false, autoDelete: false);
await ch.BasicPublishAsync("", "orders", Encoding.UTF8.GetBytes("hello"));
```

```go
// Go (github.com/rabbitmq/amqp091-go)
conn, _ := amqp.Dial(os.Getenv("AMQP_URL"))
ch, _ := conn.Channel()
ch.QueueDeclare("orders", true, false, false, false, nil)
ch.PublishWithContext(ctx, "", "orders", false, false, amqp.Publishing{Body: []byte("hello")})
```

```rust
// Rust (lapin)
let conn = Connection::connect(&std::env::var("AMQP_URL")?, ConnectionProperties::default()).await?;
let ch = conn.create_channel().await?;
ch.queue_declare("orders".into(), QueueDeclareOptions { durable: true, ..Default::default() }, FieldTable::default()).await?;
ch.basic_publish("".into(), "orders".into(), BasicPublishOptions::default(), b"hello", BasicProperties::default()).await?.await?;
```

E a mesma fila sem client AMQP nenhum, pela API nativa:

```bash
taba-cli consume orders --wait 5 --ack
```

Antes de mover um RabbitMQ que já roda, confira as definições dele:

```bash
rabbitmqctl export_definitions /tmp/definitions.json
docker run --rm -v /tmp/definitions.json:/definitions.json rafaelpontani/taba gateway check-amqp /definitions.json
```

## Use um client do Kafka

Uma aplicação escrita para o **Kafka** pode rodar no Taba **mudando só as configurações da conexão**. O nó tem um gateway que fala o protocolo do Kafka sobre os [tópicos stream](doc/pt-BR/53-streams.md): um tópico do Kafka é um stream do Taba, particionado, replicado por quórum, lido por offset ou por grupos de consumidores e com backup no S3. Um registro produzido por um client do Kafka é lido por um consumidor nativo do stream, e o contrário também, porque o stream guarda o lote byte a byte. O gateway faz parte do nó e da imagem, **desligado por padrão** (`gateway.kafka.enabled`), na porta `9092`, e a senha é um **token do Taba**:

```
bootstrap.servers=taba.example.com:9092
security.protocol=SASL_PLAINTEXT          # SASL_SSL por um balanceador com TLS
sasl.mechanism=PLAIN
sasl.jaas.config=... username="qualquer" password="<token do Taba>";
```

**Vantagens**
- **Sem mudar o código, sem client novo:** `kafka-clients` 3.x e 4.x (Java), `Confluent.Kafka` (C#), `rdkafka` (Rust), `franz-go` (Go), `kafka-python` e `kafkajs` (Node.js) rodam os mesmos cenários contra o Taba e contra o Apache Kafka 3.9 e 4.1 nos [testes de contrato dos brokers](connectors/gateway-contract-broker/README.md).
- **Poucos recursos:** num nó com 4 núcleos e 3 GB, o Taba usa **2,7 vezes menos CPU** que o Kafka para uma vazão próxima da dele, **22 MB de memória parado contra 271 MB**, e um nó fica pronto em **3 s contra 19 s** ([Desempenho](#desempenho)).
- **Nenhum broker para operar:** sem controladores e sem líderes de partição para mover por comando. As partições de um stream ficam no anel de hash como qualquer tópico, e o cluster as move quando um nó entra ou sai.
- **Filas e streams no mesmo cluster:** os mesmos tokens, o mesmo `taba-cli`, as mesmas métricas e o mesmo backup no S3 para os dois.
- **Kafka Connect e Schema Registry:** um cluster do Connect em modo distribuído e o Confluent Schema Registry rodam com o Taba como único Kafka ([como é conferido](doc/pt-BR/39-gateway.md#kafka-connect-schema-registry-e-kafka-streams)).

**Limitações** (todas no [doc 39](doc/pt-BR/39-gateway.md#diferenças-do-kafka))
- **Transações:** o produtor idempotente e o transacional funcionam, e um consumidor com `isolation.level=read_committed` só vê o que foi confirmado ([doc 39](doc/pt-BR/39-gateway.md#transações-do-kafka)).
- Um lote comprimido (gzip, snappy, lz4, zstd) é aceito e guardado sem compressão.
- **Um broker só nos metadados:** todo nó anuncia o endereço do balanceador (`gateway.kafka.advertised-address`), e qualquer nó atende qualquer partição.
- **A divisão de um grupo de consumidores é a do Taba** (partição `p` para o membro `p % n`): o assignor do client não escolhe. Os grupos do Connect e dos registros de schemas são liderados pelo seu membro, como no Kafka.
- `DescribeCluster`, `DeleteRecords` e as APIs de ACL e de cota não são atendidas; o `kafka-consumer-groups.sh` lista e descreve os grupos, e as configurações de um tópico são seis campos do stream. Um tópico só é criado automaticamente com `gateway.kafka.auto-create-topics`.
- Só um stream é um tópico do Kafka: as filas e os distribuidores não aparecem por esta porta.

### Rode com Kafka

Com o [cluster do Docker Compose](#experimente-em-um-minuto) o gateway **já vem ligado**, em `localhost:9092` (o HAProxy na frente dos três nós), com o token raiz como senha. É só para experimentar:

```bash
docker compose up -d
export TOKEN=$(docker compose run --rm --entrypoint cat taba-cli /secrets/root-token)   # Git Bash: prefixe MSYS_NO_PATHCONV=1
docker compose run --rm taba-cli topic create orders --type stream --partitions 3
```

Ou um nó para desenvolvimento (sem autenticação, então sem as configurações de SASL; nunca deve ficar exposto a uma rede):

```bash
docker run -d --name taba-dev -p 8080:8080 -p 9092:9092 \
  -e TABA_REPLICATION_FACTOR=1 -e TABA_GATEWAY_KAFKA_ENABLED=true -e TABA_GATEWAY_KAFKA_ADVERTISED_ADDRESS=localhost:9092 \
  rafaelpontani/taba
```

Com o [chart do Helm](#rode-no-kubernetes-helm), `--set gateway.kafka.enabled=true` abre a porta nos pods e cria o Service `<release>-kafka`, que os nós anunciam; `gateway.kafka.advertisedAddress` dá no lugar dele o endereço externo de um `LoadBalancer`. Todas as chaves estão na [configuração](doc/pt-BR/22-configuracao.md) e no [chart](doc/pt-BR/34-chart-helm.md).

### Conecte um client do Kafka

Em todos os exemplos o tópico se chama `orders`: é o tópico do Kafka e também o nome do stream do Taba, criado acima.

```python
# Python (confluent-kafka)
import os
from confluent_kafka import Consumer, Producer

conf = {"bootstrap.servers": "localhost:9092", "security.protocol": "SASL_PLAINTEXT",
        "sasl.mechanism": "PLAIN", "sasl.username": "taba", "sasl.password": os.environ["TOKEN"]}
producer = Producer(conf)
producer.produce("orders", key=b"customer-42", value=b'{"order": 9001}')
producer.flush()

consumer = Consumer({**conf, "group.id": "billing", "auto.offset.reset": "earliest"})
consumer.subscribe(["orders"])
record = consumer.poll(10)
print(record.value())
consumer.close()                                             # confirma o offset do grupo
```

```java
// Java (org.apache.kafka:kafka-clients)
Properties props = new Properties();
props.put("bootstrap.servers", "localhost:9092");
props.put("security.protocol", "SASL_PLAINTEXT");
props.put("sasl.mechanism", "PLAIN");
props.put("sasl.jaas.config", "org.apache.kafka.common.security.plain.PlainLoginModule required username=\"taba\" password=\"" + System.getenv("TOKEN") + "\";");
try (Producer<String, String> producer = new KafkaProducer<>(props, new StringSerializer(), new StringSerializer())) {
    producer.send(new ProducerRecord<>("orders", "customer-42", "hello")).get();
}
```

```javascript
// Node.js (kafkajs)
import { Kafka } from "kafkajs";
const kafka = new Kafka({ brokers: ["localhost:9092"], sasl: { mechanism: "plain", username: "taba", password: process.env.TOKEN } });
const producer = kafka.producer();
await producer.connect();
await producer.send({ topic: "orders", messages: [{ key: "customer-42", value: "hello" }] });
```

E os mesmos registros sem nenhum client do Kafka, pela API nativa (ler uma partição não move nenhum offset):

```bash
taba-cli consume orders --partition 0 --from earliest
```

## Como funciona por dentro

**Taba** vem de **T**ópicos **A**ssíncronos **B**alanceados e **A**utogeridos. Em tupi, *taba* é a **aldeia**: cada nó é uma oca, o cluster é a aldeia, e as mensagens circulam entre elas sem que você precise cuidar disso.

![C4 nível 0: contexto do Taba](doc/diagrams/img/pt-BR/c4-level0-context.svg)

| Letra | Promessa | Como o Taba cumpre |
|---|---|---|
| **T**ópicos | Uma API enxuta, com fila (entrega única) e distribuição por prefixo num só lugar. | Você envia a um tópico com verbos HTTP e escolhe o tipo: Tópico Fila ou Tópico Distribuidor. |
| **A**ssíncrono | O produtor envia e segue em frente. | Uma escrita é confirmada em memória por um número configurável de nós; o disco só entra no overflow. |
| **B**alanceado | Nenhum nó carrega tudo sozinho. | Um anel de hash consistente divide os tópicos em blocos e os replica em vários nós. |
| **A**utogerido | Sem coordenador e sem operação manual. | Os nós se descobrem, se monitoram e votam para tirar quem falha. Quando o nó volta, é readmitido. |

![Anel de hash: blocos e papéis](doc/diagrams/img/pt-BR/ring-hash.svg)

*O anel de hash divide o trabalho entre os nós.*

![Tópico espalhado e redundante](doc/diagrams/img/pt-BR/spread-topic.svg)

*Um tópico espalhado pelo cluster e replicado: se um nó cai, a aldeia continua de pé.*

## Pacotes oficiais

Toda versão do Taba é publicada pelo [workflow de release](doc/pt-BR/27-ci-cd.md#publicação-e-metadados) deste repositório, com o mesmo número de versão em todos os lugares; estes são os únicos nomes oficiais. Um candidato (`-rc.N`) é publicado como pré-release, que os gerenciadores de pacotes só instalam quando pedido.

| O quê | Pacote | Onde | Instalação |
|---|---|---|---|
| Servidor (imagem) | `rafaelpontani/taba` | [Docker Hub](https://hub.docker.com/r/rafaelpontani/taba), GHCR (`ghcr.io/rafaelpontani/taba`) | `docker pull rafaelpontani/taba` |
| `taba-cli` (imagem) | `rafaelpontani/taba-cli` | [Docker Hub](https://hub.docker.com/r/rafaelpontani/taba-cli), GHCR (`ghcr.io/rafaelpontani/taba-cli`) | `docker pull rafaelpontani/taba-cli` |
| `taba-cli` (binário) | `taba-cli` | [crates.io](https://crates.io/crates/taba-cli), [GitHub Releases](https://github.com/rafaelpontani/taba/releases) | `cargo install taba-cli` |
| Helm chart | `taba` | GHCR (`oci://ghcr.io/rafaelpontani/charts/taba`) | `helm install taba oci://ghcr.io/rafaelpontani/charts/taba` |
| Conector Rust | `taba-client` | [crates.io](https://crates.io/crates/taba-client) | `cargo add taba-client` |
| Conector C# | `Taba.Client`, `Taba.Client.Abstractions`, `Taba.Client.Extensions.DependencyInjection` | [nuget.org](https://www.nuget.org/packages/Taba.Client) | `dotnet add package Taba.Client` |
| Conector Node.js | `taba-client` | [npm](https://www.npmjs.com/package/taba-client) | `npm install taba-client` |
| Conector Python | `taba-client` (import `taba`) | [PyPI](https://pypi.org/project/taba-client/) | `pip install taba-client` |
| Conector Ruby | `taba-client` (require `taba`) | [RubyGems](https://rubygems.org/gems/taba-client) | `gem install taba-client` |
| Conector Go | `github.com/rafaelpontani/taba/connectors/go` | [Go module proxy](https://pkg.go.dev/github.com/rafaelpontani/taba/connectors/go) | `go get github.com/rafaelpontani/taba/connectors/go` |
| Conector Java | `io.github.rafaelpontani:taba-client` | [Maven Central](https://central.sonatype.com/artifact/io.github.rafaelpontani/taba-client) | dependência Maven/Gradle `io.github.rafaelpontani:taba-client` ([README](connectors/java/README.md)) |
| Conector PHP | `taba/client` | Ainda não está no Packagist: o pacote vem anexado a cada [Release](https://github.com/rafaelpontani/taba/releases) | [README](connectors/php/README.md) |
| Driver do OpenMessaging Benchmark | `omb-driver-taba-<versão>-all.jar` | [GitHub Releases](https://github.com/rafaelpontani/taba/releases) (não está no Maven Central: o `driver-api` do OMB não está lá) | copiar para a `lib/` do OMB ([README](connectors/omb/README.md)) |
| Provider Terraform / OpenTofu | `rafaelpontani/taba` | [Terraform Registry](https://registry.terraform.io/providers/rafaelpontani/taba), [OpenTofu Registry](https://search.opentofu.org/provider/rafaelpontani/taba) | `source = "rafaelpontani/taba"` |
| Provider Pulumi | `pulumi-taba` (npm e PyPI), `Taba.Pulumi` (.NET), `github.com/rafaelpontani/pulumi-taba/sdk` (Go) | [npm](https://www.npmjs.com/package/pulumi-taba), [PyPI](https://pypi.org/project/pulumi-taba/), [nuget.org](https://www.nuget.org/packages/Taba.Pulumi), [Go module proxy](https://pkg.go.dev/github.com/rafaelpontani/pulumi-taba/sdk) | `npm install pulumi-taba` ([README](connectors/pulumi/README.md)) |

Cada [GitHub Release](https://github.com/rafaelpontani/taba/releases) também traz os binários e os arquivos de todos os pacotes, com os checksums e a proveniência ([Verificando um release](#verificando-um-release)).

## Verificando um release

Toda versão é compilada e publicada só pelo [workflow de release](.github/workflows/release.yml), a partir do commit da sua tag, depois de todos os testes passarem. Cada artefato pode ser conferido de forma independente, sem confiar na palavra deste repositório:

| Artefato | Onde | Prova |
|---|---|---|
| Imagens `taba` e `taba-cli` | Docker Hub (`rafaelpontani/…`) e GHCR (`ghcr.io/rafaelpontani/…`) | Proveniência SLSA, SBOM, assinatura cosign; label `org.opencontainers.image.revision` = commit |
| Binários, pacotes NuGet, chart | [GitHub Releases](https://github.com/rafaelpontani/taba/releases) (imutáveis) | `SHA256SUMS` e uma atestação por arquivo |
| Crates `taba-client`, `taba-cli` | crates.io | Trusted Publishing a partir do workflow; `.cargo_vcs_info.json` com o commit |
| Pacotes `Taba.Client*` | nuget.org | Trusted Publishing; `<repository commit>` e o link da Release no `.nuspec`; SourceLink |
| Chart Helm | `oci://ghcr.io/rafaelpontani/charts/taba` | Assinatura cosign e atestação; `appVersion` = a versão |

```bash
# imagens (qualquer tag: 0.1.0, 0.1, 0, latest... todas apontam para o mesmo digest)
gh attestation verify oci://ghcr.io/rafaelpontani/taba:latest -R rafaelpontani/taba
cosign verify ghcr.io/rafaelpontani/taba:latest \
  --certificate-identity-regexp '^https://github.com/rafaelpontani/taba/.github/workflows/release.yml@refs/heads/(main|release)$' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com

# arquivos de uma Release
VERSION=0.1.1
gh release download "v$VERSION" -R rafaelpontani/taba && sha256sum -c SHA256SUMS
gh attestation verify "taba-$VERSION-x86_64-unknown-linux-musl" -R rafaelpontani/taba

# o commit dentro do binário
docker run --rm rafaelpontani/taba:latest --version     # taba 0.1.1 (commit <sha>)
```

Versões: a `main` publica as finais (`v0.1.0`) e a `release` publica as candidatas (`v0.1.0-rc.N`). As tags flutuantes (`v0.1`, `v0`, `latest`, `0.1-rc`, `rc`...) só andam para a maior versão da sua linha. O fluxo completo está em [CI/CD e releases](doc/pt-BR/27-ci-cd.md); para relatar uma vulnerabilidade, veja o [SECURITY.md](SECURITY.md).

## Documentação

A documentação é publicada em **[rafaelpontani.github.io/taba/pt-BR](https://rafaelpontani.github.io/taba/pt-BR/)**, montada a partir de `doc/` a cada mudança em `main` ([site/](site/README.md)). Ela está em [doc/](doc/README.md), uma pasta por idioma: comece em [doc/pt-BR/README.md](doc/pt-BR/README.md) para português do Brasil (resumos para IA estão em [llms.txt](llms.txt), em inglês, e em [doc/pt-BR/llms.txt](doc/pt-BR/llms.txt)) ou em [doc/en-US/README.md](doc/en-US/README.md) para inglês. As duas pastas têm o mesmo conteúdo e toda mudança vai para todas. Outros idiomas entrarão como pastas irmãs. O código, os identificadores, as rotas, as chaves de configuração e os códigos de erro estão em inglês.

## Licença

- **Servidor** (`crates/`, a imagem `taba`, o chart Helm e o resto do repositório): [GNU AGPLv3](LICENSE).
- **Conectores** (`connectors/`: `taba-client`, `taba-cli` e os pacotes `Taba.Client*`): [Apache-2.0](connectors/LICENSE).

Contribuições são bem-vindas: veja o [CONTRIBUTING.md](CONTRIBUTING.md) (em inglês). Um pull request entra depois que o autor assina o [CLA](CLA.md), uma única vez.
