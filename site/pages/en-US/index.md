---
layout: home
title: Taba
titleTemplate: Messaging that scales and manages itself

hero:
  name: Taba
  text: Messaging that scales and manages itself
  tagline: Queues, FIFO queues, pub/sub and streams behind one HTTP API, from a single Docker image, with no coordinator and no external dependencies. Bring the code you already have for Kafka, RabbitMQ, SQS or SNS.
  actions:
    - theme: brand
      text: Install
      link: /install/42-install-local
    - theme: alt
      text: First tutorial
      link: /tutorials/47-tutorial-first-app
    - theme: alt
      text: Documentation
      link: /docs/

features:
  - icon: 📨
    title: Queue and pub/sub in one API
    details: Queues (one consumer per message, redelivery, dead-letter), FIFO queues (order per group, deduplication) and distributors that copy each publication to several queues.
    link: /docs/09-topics
  - icon: 📜
    title: Streams, new in Taba
    details: Partitioned, replicated logs with offsets and consumer groups. Records stay after they are read, so read them again, in the same cluster as your queues.
    link: /docs/53-streams
  - icon: 🧩
    title: No coordinator
    details: Three or more identical nodes. A hash ring decides where each topic lives; a node that fails is voted out and rejoins by itself.
    link: /architecture/46-architecture-in-brief
  - icon: 💾
    title: Durable by quorum
    details: A message is confirmed only after a quorum of replicas has it (3 copies by default), with a continuous backup to S3.
    link: /docs/37-guarantees
  - icon: 🔌
    title: Keep your code
    details: Applications written for the AWS SDK (SQS and SNS) or for a RabbitMQ client (AMQP 0-9-1) connect by changing only the endpoint.
    link: /tutorials/52-tutorial-from-sqs-and-rabbitmq
  - icon: 🌊
    title: Kafka and RabbitMQ streams
    details: Native Kafka clients and RabbitMQ stream queues (over AMQP 0-9-1) work on the Taba streams, through gateways inside every node.
    link: /docs/39-gateway#kafka
  - icon: 📦
    title: One image, one chart
    details: A 58 MB Docker image, Docker Compose for development and a Helm chart with autoscaling (KEDA) for Kubernetes.
    link: /install/43-install-kubernetes
  - icon: 🧰
    title: Clients in eight languages
    details: C#, Java, Node.js, Python, Rust, Go, PHP and Ruby, with no dependencies, plus taba-cli with a terminal UI, Terraform and Pulumi.
    link: /docs/21-connectors
---

![Taba: three nodes; producers publish, each message has a primary node that replicates it to the other two, and consumers read and confirm with an ack.](../../../doc/diagrams/img/en-US/hero.gif)

## Use your language {#languages}

<p class="taba-lead">Official clients with no dependencies, tested against a real node on every change. Or plain HTTP, with <code>curl</code>.</p>

<div class="taba-tiles">
  <a class="taba-tile" href="/taba/docs/21-connectors"><img src="../logos/dotnet.svg" alt="" /><span>C#<small>.NET</small></span></a>
  <a class="taba-tile" href="/taba/docs/21-connectors"><img src="../logos/openjdk.svg" alt="" /><span>Java</span></a>
  <a class="taba-tile" href="/taba/docs/21-connectors"><img src="../logos/nodedotjs.svg" alt="" /><span>Node.js</span></a>
  <a class="taba-tile" href="/taba/docs/21-connectors"><img src="../logos/python.svg" alt="" /><span>Python</span></a>
  <a class="taba-tile" href="/taba/docs/21-connectors"><img src="../logos/rust.svg" alt="" /><span>Rust</span></a>
  <a class="taba-tile" href="/taba/docs/21-connectors"><img src="../logos/go.svg" alt="" /><span>Go</span></a>
  <a class="taba-tile" href="/taba/docs/21-connectors"><img src="../logos/php.svg" alt="" /><span>PHP</span></a>
  <a class="taba-tile" href="/taba/docs/21-connectors"><img src="../logos/ruby.svg" alt="" /><span>Ruby</span></a>
  <a class="taba-tile" href="/taba/tutorials/47-tutorial-first-app"><img src="../logos/curl.svg" alt="" /><span>HTTP<small>curl</small></span></a>
</div>

## Bring the code you already have {#compatible}

<div class="taba-compat">
  <a class="taba-card" href="/taba/docs/39-gateway#kafka">
    <img src="../logos/apachekafka.svg" alt="" />
    <div><strong>Kafka clients <em class="taba-new">new</em></strong><p>Producers, consumer groups and topic administration on the Taba streams. Point <code>bootstrap.servers</code> at Taba and set <code>compression.type=none</code>; compression and transactions are not supported yet.</p></div>
  </a>
  <a class="taba-card" href="/taba/docs/39-gateway#stream-queues">
    <img src="../logos/rabbitmq.svg" alt="" />
    <div><strong>RabbitMQ stream queues <em class="taba-new">new</em></strong><p><code>x-queue-type: stream</code> with <code>x-stream-offset</code>, over AMQP 0-9-1: one partition, retention by age or size. The RabbitMQ Stream protocol (port 5552) is not served.</p></div>
  </a>
  <a class="taba-card" href="/taba/tutorials/52-tutorial-from-sqs-and-rabbitmq">
    <img src="../logos/rabbitmq.svg" alt="" />
    <div><strong>RabbitMQ clients (AMQP 0-9-1)</strong><p>Work queues, <code>fanout</code>, routing by key, dead-letter and TTL. The application only changes the broker address.</p></div>
  </a>
  <a class="taba-card" href="/taba/tutorials/52-tutorial-from-sqs-and-rabbitmq">
    <img src="../logos/queue.svg" alt="" />
    <div><strong>AWS SDK: Amazon SQS and SNS</strong><p>Standard and FIFO queues, topics and subscriptions through the native SDK of each language. The application only changes the <code>endpoint</code>.</p></div>
  </a>
</div>

## Performance {#performance}

<p class="taba-lead">Taba (streams, through the Kafka gateway) against Kafka 3.8 and RabbitMQ 3.13, measured with the OpenMessaging Benchmark: one node with 4 cores and 3 GB, the same limits for all, 1 KB messages.</p>

<div class="taba-bars">
  <div class="taba-bar-card">
    <div class="taba-bar-title">Maximum throughput<small>messages per second · higher is better</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:77.5%"></i></div><b>141k</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:100%"></i></div><b>182k</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:7.6%"></i></div><b>13.9k</b></div>
  </div>
  <div class="taba-bar-card">
    <div class="taba-bar-title">Latency at 10,000 msg/s<small>p50 · lower is better</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:0.2%"></i></div><b>1 ms</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:0.3%"></i></div><b>2 ms</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:100%"></i></div><b>612 ms</b></div>
  </div>
  <div class="taba-bar-card">
    <div class="taba-bar-title">CPU at 10,000 msg/s<small>cores in use, average · lower is better</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:17.2%"></i></div><b>0.43</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:59.2%"></i></div><b>1.48</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:100%"></i></div><b>2.50</b></div>
  </div>
  <div class="taba-bar-card">
    <div class="taba-bar-title">Memory at rest<small>after starting, no load · lower is better</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:8.1%"></i></div><b>22 MB</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:100%"></i></div><b>271 MB</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:73.4%"></i></div><b>199 MB</b></div>
  </div>
  <div class="taba-bar-card">
    <div class="taba-bar-title">Peak memory at 10,000 msg/s<small>highest in the run · lower is better</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:10.2%"></i></div><b>135 MB</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:100%"></i></div><b>1,323 MB</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:72.4%"></i></div><b>958 MB</b></div>
  </div>
  <div class="taba-bar-card">
    <div class="taba-bar-title">Startup time of a node<small>from start to healthy · lower is better</small></div>
    <div class="taba-bar taba"><span>Taba</span><div class="track"><i style="--w:15.8%"></i></div><b>3 s</b></div>
    <div class="taba-bar"><span>Kafka</span><div class="track"><i style="--w:100%"></i></div><b>19 s</b></div>
    <div class="taba-bar"><span>RabbitMQ</span><div class="track"><i style="--w:68.4%"></i></div><b>13 s</b></div>
  </div>
</div>

<div class="taba-chips">
  <div class="taba-chip"><b>3 to 6×</b><span>less CPU</span></div>
  <div class="taba-chip"><b>7 to 10×</b><span>less peak memory</span></div>
  <div class="taba-chip"><b>3 s</b><span>to start a node</span></div>
  <div class="taba-chip"><b>10×</b><span>RabbitMQ's throughput</span></div>
</div>

<p class="taba-note">One run on a laptop, with the same limits for all: it shows the order of magnitude. <a href="/taba/docs/38-benchmarks#results">Full numbers, limits and how to reproduce →</a></p>

## taba-cli: the cluster and the queues in your terminal {#taba-cli}

<div class="taba-cli">
  <div class="taba-cli-text">
    <p>A full-screen interface to <strong>watch and operate</strong> the cluster without opening a web console:</p>
    <ul>
      <li>the health of each node, with charts, and draining a node</li>
      <li>the queues with depth, publish and consume rates and flow charts</li>
      <li>publish, read and acknowledge messages; create and delete topics</li>
      <li>streams browsed like in a Kafka UI: newest first and live, find a text, go to a key or a moment, the lag of each consumer group and moving a group</li>
      <li>the SQS, SNS, AMQP and Kafka gateways of each node</li>
      <li>tokens and cluster profiles, in English or Portuguese</li>
    </ul>
    <p>Install it with Cargo, download the Release binary or use the Docker image <code>rafaelpontani/taba-cli</code>; <code>taba-cli</code> with no arguments opens the interface.</p>
    <div class="language-bash"><pre><code>cargo install taba-cli
taba-cli</code></pre></div>
    <p><a class="taba-button" href="/taba/docs/20b-cli-ui">Take the tour</a></p>
  </div>
  <img class="taba-shot" src="../../../doc/diagrams/img/en-US/tui-topics.png" alt="The Topics tab of taba-cli: queues with depth, rates and charts" />
</div>

<div class="taba-shots">
  <img class="taba-shot" src="../../../doc/diagrams/img/en-US/tui-cluster.png" alt="The Cluster tab of taba-cli: the nodes and the charts of the selected node" />
  <img class="taba-shot" src="../../../doc/diagrams/img/en-US/tui-queue-chart.png" alt="The flow chart of a queue in full screen" />
</div>

<div class="taba-shots">
  <img class="taba-shot" src="../../../doc/diagrams/img/en-US/tui-stream.png" alt="The records of a stream, newest first, with a consumer group as a reference: its lag and the records it has not processed" />
  <img class="taba-shot" src="../../../doc/diagrams/img/en-US/tui-stream-partitions.png" alt="The partitions of a stream and the lag of each consumer group" />
</div>

<div class="taba-shots">
  <img class="taba-shot" src="../../../doc/diagrams/img/en-US/tui-stream-charts.png" alt="The charts of a stream: the lag of the groups, the growth and the end of each partition" />
  <img class="taba-shot" src="../../../doc/diagrams/img/en-US/tui-gateways.png" alt="The Gateways tab: SQS, SNS, AMQP and Kafka per node" />
</div>

## Runs where you already run {#runs-where}

<div class="taba-tiles">
  <a class="taba-tile" href="/taba/install/42-install-local"><img src="../logos/docker.svg" alt="" /><span>Docker<small>one image</small></span></a>
  <a class="taba-tile" href="/taba/install/43-install-kubernetes"><img src="../logos/kubernetes.svg" alt="" /><span>Kubernetes</span></a>
  <a class="taba-tile" href="/taba/docs/34-helm-chart"><img src="../logos/helm.svg" alt="" /><span>Helm<small>chart</small></span></a>
  <a class="taba-tile" href="/taba/docs/40-terraform"><img src="../logos/terraform.svg" alt="" /><span>Terraform<small>OpenTofu</small></span></a>
  <a class="taba-tile" href="/taba/docs/41-pulumi"><img src="../logos/pulumi.svg" alt="" /><span>Pulumi</span></a>
  <a class="taba-tile" href="/taba/docs/13-observability"><img src="../logos/prometheus.svg" alt="" /><span>Prometheus<small>metrics</small></span></a>
  <a class="taba-tile" href="/taba/docs/13-observability"><img src="../logos/opentelemetry.svg" alt="" /><span>OpenTelemetry<small>OTLP</small></span></a>
</div>

<p class="taba-trademarks">Names and logos are trademarks of their owners and appear here only to say what Taba works with; Taba is not affiliated with them. Icons: <a href="https://simpleicons.org/">Simple Icons</a> (CC0).</p>

## Where to start

| You are… | Start here |
|---|---|
| **Someone who will use** Taba in an application | [Install locally](/install/42-install-local) → [First application](/tutorials/47-tutorial-first-app) → [Topics](/docs/09-topics) → [Delivery](/docs/12-delivery) → [Connectors](/docs/21-connectors) |
| **Someone who will operate** a cluster | [Architecture in brief](/architecture/46-architecture-in-brief) → [Kubernetes](/install/43-install-kubernetes) → [Scale](/install/44-scale) → [Configure](/install/45-configure) → [Operations](/docs/23-operations) |
| **Someone moving from SQS, SNS or RabbitMQ** | [From SQS and RabbitMQ](/tutorials/52-tutorial-from-sqs-and-rabbitmq) → [Gateway](/docs/39-gateway) |
| **Someone moving from Kafka** | [Streams](/docs/53-streams) → [Kafka gateway](/docs/39-gateway#kafka) |
| **Someone who will contribute** code | [Concepts](/docs/03-concepts) → [Architecture](/docs/04-architecture) → [Conventions](/docs/24-conventions) → [Testing](/docs/25-testing) |
| **An AI** (agent) | [`llms.txt`](https://rafaelpontani.github.io/taba/llms.txt) → [Concepts](/docs/03-concepts) → the document of the subject |
