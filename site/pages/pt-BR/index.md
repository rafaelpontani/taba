---
layout: home
title: Taba
titleTemplate: Mensageria que escala e se administra sozinha

hero:
  name: Taba
  text: Mensageria que escala e se administra sozinha
  tagline: Filas, filas FIFO, pub/sub e streams numa única API HTTP, a partir de uma única imagem Docker, sem coordenador e sem dependências externas. Traga o código que você já tem para Kafka, RabbitMQ, SQS ou SNS.
  actions:
    - theme: brand
      text: Instalar
      link: /pt-BR/install/42-instalacao-local
    - theme: alt
      text: Primeiro tutorial
      link: /pt-BR/tutorials/47-tutorial-primeira-aplicacao
    - theme: alt
      text: Documentação
      link: /pt-BR/docs/

features:
  - icon: 📨
    title: Fila e pub/sub numa API só
    details: Filas (um consumidor por mensagem, reentrega, dead-letter), filas FIFO (ordem por grupo, deduplicação) e distribuidores que copiam cada publicação para várias filas.
    link: /pt-BR/docs/09-topicos
  - icon: 📜
    title: Streams, a novidade do Taba
    details: Logs particionados e replicados, com offsets e grupos de consumidores. O registro fica depois de lido, para ler de novo, no mesmo cluster das suas filas.
    link: /pt-BR/docs/53-streams
  - icon: 🧩
    title: Sem coordenador
    details: Três ou mais nós iguais. Um anel de hash decide onde mora cada tópico; um nó que falha é votado para fora e volta sozinho.
    link: /pt-BR/architecture/46-arquitetura-resumida
  - icon: 💾
    title: Durável por quórum
    details: Uma mensagem só é confirmada depois que um quórum de réplicas a tem (3 cópias por padrão), com backup contínuo no S3.
    link: /pt-BR/docs/37-garantias
  - icon: 🔌
    title: Mantenha o seu código
    details: Aplicações escritas para o AWS SDK (SQS e SNS) ou para um cliente RabbitMQ (AMQP 0-9-1) se conectam trocando só o endereço.
    link: /pt-BR/tutorials/52-tutorial-vindo-do-sqs-e-rabbitmq
  - icon: 🌊
    title: Streams do Kafka e do RabbitMQ
    details: Clientes nativos do Kafka e filas stream do RabbitMQ (por AMQP 0-9-1) funcionam sobre os streams do Taba, por gateways dentro de cada nó.
    link: /pt-BR/docs/39-gateway#kafka
  - icon: 📦
    title: Uma imagem, um chart
    details: Uma imagem Docker de 58 MB, o Docker Compose para desenvolver e um chart Helm com autoscaling (KEDA) para o Kubernetes.
    link: /pt-BR/install/43-instalacao-kubernetes
  - icon: 🧰
    title: Clientes em oito linguagens
    details: C#, Java, Node.js, Python, Rust, Go, PHP e Ruby, sem dependências, mais o taba-cli com interface de terminal, Terraform e Pulumi.
    link: /pt-BR/docs/21-conectores
---

![Taba: três nós; produtores publicam, cada mensagem tem um nó primário que a replica nos outros dois, e consumidores leem e confirmam com ack.](../../../doc/diagrams/img/pt-BR/hero.gif)

## Use da sua linguagem {#languages}

<p class="taba-lead">Clientes oficiais, sem dependências, testados contra um nó de verdade a cada mudança. Ou HTTP puro, com <code>curl</code>.</p>

<div class="taba-tiles">
  <a class="taba-tile" href="/taba/pt-BR/docs/21-conectores"><img src="../logos/dotnet.svg" alt="" /><span>C#<small>.NET</small></span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/21-conectores"><img src="../logos/openjdk.svg" alt="" /><span>Java</span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/21-conectores"><img src="../logos/nodedotjs.svg" alt="" /><span>Node.js</span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/21-conectores"><img src="../logos/python.svg" alt="" /><span>Python</span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/21-conectores"><img src="../logos/rust.svg" alt="" /><span>Rust</span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/21-conectores"><img src="../logos/go.svg" alt="" /><span>Go</span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/21-conectores"><img src="../logos/php.svg" alt="" /><span>PHP</span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/21-conectores"><img src="../logos/ruby.svg" alt="" /><span>Ruby</span></a>
  <a class="taba-tile" href="/taba/pt-BR/tutorials/47-tutorial-primeira-aplicacao"><img src="../logos/curl.svg" alt="" /><span>HTTP<small>curl</small></span></a>
</div>

## Traga o código que você já tem {#compatible}

<div class="taba-compat">
  <a class="taba-card" href="/taba/pt-BR/docs/39-gateway#kafka">
    <img src="../logos/apachekafka.svg" alt="" />
    <div><strong>Clientes Kafka <em class="taba-new">novo</em></strong><p>Produtores, grupos de consumidores e administração de tópicos sobre os streams do Taba. Aponte o <code>bootstrap.servers</code> para o Taba e use <code>compression.type=none</code>; compressão e transações ainda não são suportadas.</p></div>
  </a>
  <a class="taba-card" href="/taba/pt-BR/docs/39-gateway#filas-do-tipo-stream">
    <img src="../logos/rabbitmq.svg" alt="" />
    <div><strong>Filas stream do RabbitMQ <em class="taba-new">novo</em></strong><p><code>x-queue-type: stream</code> com <code>x-stream-offset</code>, por AMQP 0-9-1: uma partição, retenção por idade ou tamanho. O protocolo RabbitMQ Stream (porta 5552) não é atendido.</p></div>
  </a>
  <a class="taba-card" href="/taba/pt-BR/tutorials/52-tutorial-vindo-do-sqs-e-rabbitmq">
    <img src="../logos/rabbitmq.svg" alt="" />
    <div><strong>Clientes RabbitMQ (AMQP 0-9-1)</strong><p>Filas de trabalho, <code>fanout</code>, roteamento por chave, dead-letter e TTL. A aplicação só troca o endereço do broker.</p></div>
  </a>
  <a class="taba-card" href="/taba/pt-BR/tutorials/52-tutorial-vindo-do-sqs-e-rabbitmq">
    <img src="../logos/queue.svg" alt="" />
    <div><strong>AWS SDK: Amazon SQS e SNS</strong><p>Filas padrão e FIFO, tópicos e assinaturas pelo SDK nativo de cada linguagem. A aplicação só troca o <code>endpoint</code>.</p></div>
  </a>
</div>

## Desempenho {#performance}

<p class="taba-lead">O Taba (streams, pelo gateway Kafka) contra o Kafka 3.8 e o RabbitMQ 3.13, medidos com o OpenMessaging Benchmark: um nó com 4 núcleos e 3 GB, os mesmos limites para todos, mensagens de 1 KB.</p>

<div class="taba-bars">
  <div class="taba-bar-card">
    <div class="taba-bar-title">Vazão máxima<small>mensagens por segundo · maior é melhor</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:77.5%"></i></div><b>141 mil</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:100%"></i></div><b>182 mil</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:7.6%"></i></div><b>13,9 mil</b></div>
  </div>
  <div class="taba-bar-card">
    <div class="taba-bar-title">Latência a 10.000 msg/s<small>p50 · menor é melhor</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:0.2%"></i></div><b>1 ms</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:0.3%"></i></div><b>2 ms</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:100%"></i></div><b>612 ms</b></div>
  </div>
  <div class="taba-bar-card">
    <div class="taba-bar-title">CPU a 10.000 msg/s<small>núcleos em uso, média · menor é melhor</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:17.2%"></i></div><b>0,43</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:59.2%"></i></div><b>1,48</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:100%"></i></div><b>2,50</b></div>
  </div>
  <div class="taba-bar-card">
    <div class="taba-bar-title">Memória parado<small>depois de subir, sem carga · menor é melhor</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:8.1%"></i></div><b>22 MB</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:100%"></i></div><b>271 MB</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:73.4%"></i></div><b>199 MB</b></div>
  </div>
  <div class="taba-bar-card">
    <div class="taba-bar-title">Memória máxima a 10.000 msg/s<small>pico na rodada · menor é melhor</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:10.2%"></i></div><b>135 MB</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:100%"></i></div><b>1.323 MB</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:72.4%"></i></div><b>958 MB</b></div>
  </div>
  <div class="taba-bar-card">
    <div class="taba-bar-title">Tempo de subida de um nó<small>do start até ficar saudável · menor é melhor</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:15.8%"></i></div><b>3 s</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:100%"></i></div><b>19 s</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:68.4%"></i></div><b>13 s</b></div>
  </div>
</div>

<div class="taba-chips">
  <div class="taba-chip"><b>3 a 6×</b><span>menos CPU</span></div>
  <div class="taba-chip"><b>7 a 10×</b><span>menos memória no pico</span></div>
  <div class="taba-chip"><b>3 s</b><span>para subir um nó</span></div>
  <div class="taba-chip"><b>10×</b><span>a vazão do RabbitMQ</span></div>
</div>

<p class="taba-note">Rodada num notebook, com os mesmos limites para todos: indica a ordem de grandeza. <a href="/taba/pt-BR/docs/38-benchmarks#resultados">Números completos, limitações e como reproduzir →</a></p>

## taba-cli: o cluster e as filas no terminal {#taba-cli}

<div class="taba-cli">
  <div class="taba-cli-text">
    <p>Uma interface em tela cheia para <strong>ver e operar</strong> o cluster sem abrir um painel web:</p>
    <ul>
      <li>a saúde de cada nó, com gráficos, e o drain de um nó</li>
      <li>as filas com profundidade, taxas de publicação e consumo e gráficos de fluxo</li>
      <li>publicar, ler e confirmar mensagens; criar e apagar tópicos</li>
      <li>streams navegados como numa interface do Kafka: do mais novo, ao vivo, buscar um texto, ir a uma chave ou a um momento, o atraso de cada grupo de consumidores e mover um grupo</li>
      <li>os gateways SQS, SNS, AMQP e Kafka de cada nó</li>
      <li>tokens e perfis de cluster, em português ou inglês</li>
    </ul>
    <p>Instale com o Cargo, baixe o binário da Release ou use a imagem Docker <code>rafaelpontani/taba-cli</code>; <code>taba-cli</code> sem argumentos abre a interface.</p>
    <div class="language-bash"><pre><code>cargo install taba-cli
taba-cli</code></pre></div>
    <p><a class="taba-button" href="/taba/pt-BR/docs/20b-cli-ui">Conheça a interface</a></p>
  </div>
  <img class="taba-shot" src="../../../doc/diagrams/img/pt-BR/tui-topics.png" alt="A aba Tópicos do taba-cli: filas com profundidade, taxas e gráficos" />
</div>

<div class="taba-shots">
  <img class="taba-shot" src="../../../doc/diagrams/img/pt-BR/tui-cluster.png" alt="A aba Cluster do taba-cli: os nós e os gráficos do nó selecionado" />
  <img class="taba-shot" src="../../../doc/diagrams/img/pt-BR/tui-queue-chart.png" alt="O gráfico de fluxo de uma fila em tela cheia" />
</div>

<div class="taba-shots">
  <img class="taba-shot" src="../../../doc/diagrams/img/pt-BR/tui-stream.png" alt="Os registros de um stream, do mais novo ao mais antigo, com um grupo de consumidores como referência: o seu atraso e os registros que ainda não processou" />
  <img class="taba-shot" src="../../../doc/diagrams/img/pt-BR/tui-stream-partitions.png" alt="As partições de um stream e o atraso de cada grupo de consumidores" />
</div>

<div class="taba-shots">
  <img class="taba-shot" src="../../../doc/diagrams/img/pt-BR/tui-stream-charts.png" alt="Os gráficos de um stream: o atraso dos grupos, o crescimento e o fim de cada partição" />
  <img class="taba-shot" src="../../../doc/diagrams/img/pt-BR/tui-gateways.png" alt="A aba Gateways: SQS, SNS, AMQP e Kafka por nó" />
</div>

## Roda onde você já roda {#runs-where}

<div class="taba-tiles">
  <a class="taba-tile" href="/taba/pt-BR/install/42-instalacao-local"><img src="../logos/docker.svg" alt="" /><span>Docker<small>uma imagem</small></span></a>
  <a class="taba-tile" href="/taba/pt-BR/install/43-instalacao-kubernetes"><img src="../logos/kubernetes.svg" alt="" /><span>Kubernetes</span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/34-chart-helm"><img src="../logos/helm.svg" alt="" /><span>Helm<small>chart</small></span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/40-terraform"><img src="../logos/terraform.svg" alt="" /><span>Terraform<small>OpenTofu</small></span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/41-pulumi"><img src="../logos/pulumi.svg" alt="" /><span>Pulumi</span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/13-observabilidade"><img src="../logos/prometheus.svg" alt="" /><span>Prometheus<small>métricas</small></span></a>
  <a class="taba-tile" href="/taba/pt-BR/docs/13-observabilidade"><img src="../logos/opentelemetry.svg" alt="" /><span>OpenTelemetry<small>OTLP</small></span></a>
</div>

<p class="taba-trademarks">Os nomes e logotipos são marcas dos seus donos e aparecem aqui só para dizer com o que o Taba funciona; o Taba não é afiliado a eles. Ícones: <a href="https://simpleicons.org/">Simple Icons</a> (CC0).</p>

## Por onde começar

| Você é… | Comece por aqui |
|---|---|
| **Quem vai usar** o Taba numa aplicação | [Instalar localmente](/pt-BR/install/42-instalacao-local) → [Primeira aplicação](/pt-BR/tutorials/47-tutorial-primeira-aplicacao) → [Tópicos](/pt-BR/docs/09-topicos) → [Entrega](/pt-BR/docs/12-entrega) → [Conectores](/pt-BR/docs/21-conectores) |
| **Quem vai operar** um cluster | [Arquitetura resumida](/pt-BR/architecture/46-arquitetura-resumida) → [Kubernetes](/pt-BR/install/43-instalacao-kubernetes) → [Escalar](/pt-BR/install/44-escalar) → [Configurar](/pt-BR/install/45-configurar) → [Operação](/pt-BR/docs/23-operacao) |
| **Quem vem do SQS, SNS ou RabbitMQ** | [Vindo do SQS e do RabbitMQ](/pt-BR/tutorials/52-tutorial-vindo-do-sqs-e-rabbitmq) → [Gateway](/pt-BR/docs/39-gateway) |
| **Quem vem do Kafka** | [Streams](/pt-BR/docs/53-streams) → [Gateway Kafka](/pt-BR/docs/39-gateway#kafka) |
| **Quem vai contribuir** com código | [Conceitos](/pt-BR/docs/03-conceitos) → [Arquitetura](/pt-BR/docs/04-arquitetura) → [Convenções](/pt-BR/docs/24-convencoes) → [Testes](/pt-BR/docs/25-testes) |
| **Uma IA** (agente) | [`llms.txt`](https://rafaelpontani.github.io/taba/pt-BR/llms.txt) → [Conceitos](/pt-BR/docs/03-conceitos) → o documento do assunto |
