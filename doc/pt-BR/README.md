---
título: Documentação do Taba (pt-BR)
resumo: Índice da documentação em português, com a ordem de leitura para cada perfil.
tipo: referência
status: estável
verificado-em: 2026-12-23
fontes: [README.md, AGENTS.md, crates/taba-node/src/lib.rs]
---

# Taba — documentação (pt-BR)

O Taba é um sistema de mensageria open source, de uma só imagem Docker, que reúne **fila** (cada mensagem para um consumidor) e **distribuição** (cada publicação copiada para várias filas) na mesma API HTTP. Esta documentação descreve **como ele é hoje**, para quem nunca viu o projeto.

> **Como ler os selos de status.** Cada recurso descrito aqui leva uma marca: ✅ implementado (existe código **e** teste), 🟡 parcial (o texto diz o que falta), ⬜ planejado (ainda não existe), ⚠️ limite conhecido (descrito no próprio documento; o que tem tarefa leva um código `PRB-…` do [roadmap](32-roadmap.md)).

> **De onde vem esta documentação.** Os documentos do desenho original foram escritos antes do código, para guiá-lo, e saíram da árvore (estão no histórico do git). Esta pasta foi escrita **depois**, lendo o código. Quando os dois divergem, vale o código.

## Por onde começar

| Você é… | Leia nesta ordem |
|---|---|
| **Quem vai usar** o Taba numa aplicação | [01](01-visao-geral.md) → [02](02-inicio-rapido.md) → [03](03-conceitos.md) → [09](09-topicos.md) → [12](12-entrega.md) → [16](16-api-cliente.md) → [21](21-conectores.md) |
| **Quem vai operar** um cluster | [01](01-visao-geral.md) → [02](02-inicio-rapido.md) → [03](03-conceitos.md) → [07](07-cluster.md) → [22](22-configuracao.md) → [23](23-operacao.md) → [33](33-backup-s3.md) → [34](34-chart-helm.md) → [13](13-observabilidade.md) → [14](14-seguranca.md) |
| **Quem vai contribuir** com o código | [03](03-conceitos.md) → [04](04-arquitetura.md) → [06](06-anel-e-replicacao.md) → [10](10-publicacao.md) → [24](24-convencoes.md) → [25](25-testes.md) → [26](26-casos-de-uso.md) |
| **Uma IA** (agente) que vai ler ou alterar o projeto | [llms.txt](llms.txt) → [03](03-conceitos.md) → [04](04-arquitetura.md) → o documento do assunto → [24](24-convencoes.md) |

## Índice

### Guias — instalação, arquitetura resumida, tutoriais

Páginas orientadas a tarefas, as mesmas que abrem as abas do [site](https://rafaelpontani.github.io/taba/pt-BR/). Os tutoriais mostram programas em curl e nos oito conectores que o `connectors/examples/run.sh` roda contra um nó de verdade.

| Arquivo | Conteúdo |
|---|---|
| [42-instalacao-local.md](42-instalacao-local.md) | Instalar localmente (desenvolvedores): um nó com Docker, o cluster de três nós do Compose, do código, `taba-cli` |
| [43-instalacao-kubernetes.md](43-instalacao-kubernetes.md) | Instalar no Kubernetes com o chart Helm: instalação, acesso à API, tokens, conferir, atualizar, desinstalar |
| [44-escalar.md](44-escalar.md) | Escalar: quantos nós, acrescentar e tirar nós (drain), KEDA, atualizar sem parada |
| [45-configurar.md](45-configurar.md) | Configurar: onde fica a configuração, as chaves comuns, receitas (tokens, backup em S3, gateways) |
| [46-arquitetura-resumida.md](46-arquitetura-resumida.md) | Arquitetura resumida: o Taba numa página |
| [47-tutorial-primeira-aplicacao.md](47-tutorial-primeira-aplicacao.md) | Tutorial: criar uma fila, publicar, consumir, ack |
| [48-tutorial-fila-de-trabalho.md](48-tutorial-fila-de-trabalho.md) | Tutorial: uma fila de trabalho (invisibilidade, reentrega, dead-letter) |
| [49-tutorial-pub-sub.md](49-tutorial-pub-sub.md) | Tutorial: publicar uma vez, entregar a muitos (tópico distribuidor) |
| [50-tutorial-fifo.md](50-tutorial-fifo.md) | Tutorial: ordem por grupo e deduplicação (FIFO) |
| [51-tutorial-lotes.md](51-tutorial-lotes.md) | Tutorial: publicar e confirmar em lotes |
| [52-tutorial-vindo-do-sqs-e-rabbitmq.md](52-tutorial-vindo-do-sqs-e-rabbitmq.md) | Tutorial: rodar uma aplicação SQS/SNS ou RabbitMQ no Taba trocando só o endereço |

### Parte A — Entender

| Arquivo | Conteúdo |
|---|---|
| [01-visao-geral.md](01-visao-geral.md) | O que é o Taba, para quem, objetivos e requisitos com o estado de cada um, o que ele não é |
| [02-inicio-rapido.md](02-inicio-rapido.md) | Subir o cluster de três nós, publicar e consumir, derrubar um nó |
| [03-conceitos.md](03-conceitos.md) | O modelo mental em uma página: nó, cluster, tópico, mensagem, bloco, anel, quórum |
| [54-novidades.md](54-novidades.md) | Novidades: o que cada versão trouxe, da mais nova para a mais antiga (o topo de cada Release do GitHub) |

### Parte B — Como funciona por dentro

| Arquivo | Conteúdo |
|---|---|
| [04-arquitetura.md](04-arquitetura.md) | Camadas do nó, as três portas, composição, mapa de módulos |
| [05-dependencias.md](05-dependencias.md) | Bibliotecas, ferramentas e dependências de sistema, e por quê |
| [06-anel-e-replicacao.md](06-anel-e-replicacao.md) | Hash circular, blocos, papéis primário/secundário/terciário |
| [07-cluster.md](07-cluster.md) | Entrada, falha, votação, freezing, retorno, drain, sincronização, perfil de um nó |
| [08-armazenamento.md](08-armazenamento.md) | Memória, overflow em disco, SQLite, reinício |

### Parte C — Especificação funcional

| Arquivo | Conteúdo |
|---|---|
| [09-topicos.md](09-topicos.md) | Fila, distribuidor, fila volátil, FIFO, dead-letter |
| [53-streams.md](53-streams.md) | Tópicos do tipo stream: o log particionado e replicado no estilo do Kafka, offsets, grupos de consumidores, réplica por fetch |
| [55-transacoes.md](55-transacoes.md) | Transações: confirmar e publicar tudo ou nada, pela API, pelos conectores, por Kafka e por AMQP |
| [10-publicacao.md](10-publicacao.md) | O caminho de uma mensagem publicada |
| [11-durabilidade.md](11-durabilidade.md) | O que é garantido, o que não é, e em que cenário |
| [12-entrega.md](12-entrega.md) | Consumo, long polling, invisibilidade, ack, limite de entregas, grupos |
| [13-observabilidade.md](13-observabilidade.md) | Métricas, saúde, condições, traces, logs |
| [14-seguranca.md](14-seguranca.md) | Tokens, TLS mútuo do cluster, rate limit, IP do cliente |

### Parte D — Interfaces

| Arquivo | Conteúdo |
|---|---|
| [15-api-visao-geral.md](15-api-visao-geral.md) | As três APIs e as convenções comuns |
| [16-api-cliente.md](16-api-cliente.md) | Tópicos, mensagens e tokens, rota a rota |
| [17-api-operacao.md](17-api-operacao.md) | Saúde, métricas e drain |
| [18-api-cluster.md](18-api-cluster.md) | Rotas entre nós e o canal permanente |
| [19-erros-e-limites.md](19-erros-e-limites.md) | Catálogo de erros e limites |
| [20-cli.md](20-cli.md) | `taba` (servidor) e `taba-cli` (cliente) |
| [20b-cli-ui.md](20b-cli-ui.md) | A interface em tela cheia (`taba-cli tui`): abrir, configurar, telas e teclas |
| [21-conectores.md](21-conectores.md) | Bibliotecas de cliente e o contrato comum |

### Parte E — Operar

| Arquivo | Conteúdo |
|---|---|
| [22-configuracao.md](22-configuracao.md) | Todos os parâmetros e padrões |
| [23-operacao.md](23-operacao.md) | Runbook: subir, escalar, retirar, diagnosticar, backup, parar e iniciar |
| [33-backup-s3.md](33-backup-s3.md) | Backup opcional em S3: o que vai ao bucket, restauração, evicção, flush, parada |
| [34-chart-helm.md](34-chart-helm.md) | Chart Helm: o que cria, todos os values (Ingress, MinIO/S3, coletor Prometheus/Telegraf, OTLP, KEDA) |
| [35-chart-helm-casos-de-uso.md](35-chart-helm-casos-de-uso.md) | Chart Helm: modos de operação e os testes em bash de cada um |

### Parte F — Contribuir

| Arquivo | Conteúdo |
|---|---|
| [24-convencoes.md](24-convencoes.md) | Código, API, pastas, idioma |
| [25-testes.md](25-testes.md) | Níveis de teste e como escrever um |
| [36-problemas-conhecidos.md](36-problemas-conhecidos.md) | Índice dos problemas conhecidos: os abertos, onde estão os abertos e os corrigidos, e como uma seção é escrita |
| [36a-problemas-conhecidos.md](36a-problemas-conhecidos.md) | Problemas conhecidos ainda abertos: testes intermitentes (alguns desligados no CI), a causa achada até agora e o próximo passo |
| [36f-problemas-conhecidos.md](36f-problemas-conhecidos.md) | Problemas conhecidos já corrigidos: causa, correção e verificação, guardados como histórico e para quando um voltar |
| [37-garantias.md](37-garantias.md) | As garantias como regras checáveis (I1 a I6) e a rodada de caos que as verifica |
| [38-benchmarks.md](38-benchmarks.md) | O benchmark comparativo local (`bench/run.sh`): regras de justiça, níveis de durabilidade, workloads e o relatório |
| [39-gateway.md](39-gateway.md) | O gateway para os SDKs da AWS: SQS e SNS em portas do nó, as chaves de acesso, o que é suportado e as diferenças do SQS e do SNS |
| [40-terraform.md](40-terraform.md) | O provider Terraform e OpenTofu: filas, distribuidores e tokens como código, `force_destroy`, `create_or_update`, o segredo do token no estado, testes e publicação |
| [41-pulumi.md](41-pulumi.md) | O provider Pulumi: o provider Terraform ligado ao TypeScript, Python, .NET e Go; instalação, `createOrUpdate`, substituição e rotação, testes e publicação |
| [26-casos-de-uso.md](26-casos-de-uso.md) | O formato `UC-…` e a regra de cobertura |
| [26a-casos-de-uso-implementados.md](26a-casos-de-uso-implementados.md) | Casos com teste |
| [26b-casos-de-uso-planejados.md](26b-casos-de-uso-planejados.md) | Casos sem teste ainda |
| [27-ci-cd.md](27-ci-cd.md) | Workflows, imagens e releases |

### Parte G — Referência e projeto

| Arquivo | Conteúdo |
|---|---|
| [28-glossario.md](28-glossario.md) | Termos do projeto |
| [29-mapa-mental.md](29-mapa-mental.md) | O projeto em um mapa |
| [30-decisoes.md](30-decisoes.md) | Por que cada coisa é como é |
| [32-roadmap.md](32-roadmap.md) | O que vem a seguir |

## Convenções desta documentação

- Esta pasta tem uma **versão espelho em inglês**, [`../en-US/`](../en-US/README.md), com os mesmos arquivos (o prefixo `NN-` é a identidade; o resto do nome está em inglês). **Toda mudança aqui deve ser aplicada também lá** ([24-convencoes.md](24-convencoes.md#documentação-em-vários-idiomas)).
- Texto em português do Brasil. Identificadores (rotas, chaves de configuração, campos, códigos de erro) ficam em inglês, em `código`.
- Um nome como `05-particionamento-replicacao.md`, sem pasta, é um documento do desenho original (escrito antes do código), **removido** da árvore: está no histórico do git, no commit `71183b9` e anteriores. Onde ele e o código divergem, vale o código.
- Todo arquivo começa com metadados (`resumo`, `status`, `verificado-em`, `fontes`) e termina com **Fontes e provas**: os caminhos no código e os casos de uso `UC-…` que comprovam o que foi dito.
- Os diagramas são imagens SVG geradas de JSON em `doc/diagrams/source/` (o índice está em [24-convencoes.md](24-convencoes.md#índice-dos-diagramas)); o SVG é a saída, o JSON é a fonte.
- Links entre arquivos usam o nome do arquivo; não há numeração de seções contínua entre arquivos como na documentação histórica.
