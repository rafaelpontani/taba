<script setup lang="ts">
// The logos beside the title of the home: everything Taba works with, at a glance. Each one leads to the section of
// the home that says why it is there (the {#id} anchors of site/pages/<language>/index.md).
import { computed } from 'vue'
import { useData } from 'vitepress'
import dotnet from '../../pages/logos/dotnet.svg'
import openjdk from '../../pages/logos/openjdk.svg'
import nodedotjs from '../../pages/logos/nodedotjs.svg'
import python from '../../pages/logos/python.svg'
import rust from '../../pages/logos/rust.svg'
import go from '../../pages/logos/go.svg'
import php from '../../pages/logos/php.svg'
import ruby from '../../pages/logos/ruby.svg'
import curl from '../../pages/logos/curl.svg'
import apachekafka from '../../pages/logos/apachekafka.svg'
import rabbitmq from '../../pages/logos/rabbitmq.svg'
import queue from '../../pages/logos/queue.svg'
import tabaCli from '../../pages/logos/taba-cli.svg'
import docker from '../../pages/logos/docker.svg'
import kubernetes from '../../pages/logos/kubernetes.svg'
import helm from '../../pages/logos/helm.svg'
import terraform from '../../pages/logos/terraform.svg'
import pulumi from '../../pages/logos/pulumi.svg'
import prometheus from '../../pages/logos/prometheus.svg'
import opentelemetry from '../../pages/logos/opentelemetry.svg'

const { lang } = useData()
const pt = computed(() => lang.value === 'pt-BR')

const logos = computed(() => {
  const client = pt.value ? 'cliente oficial' : 'official client'
  const compatible = pt.value ? 'compatível: só troque o endereço' : 'compatible: change only the address'
  return [
    { src: dotnet, short: 'C#', name: 'C# / .NET', why: client, to: 'languages' },
    { src: openjdk, short: 'Java', name: 'Java', why: client, to: 'languages' },
    { src: nodedotjs, short: 'Node.js', name: 'Node.js', why: client, to: 'languages' },
    { src: python, short: 'Python', name: 'Python', why: client, to: 'languages' },
    { src: rust, short: 'Rust', name: 'Rust', why: client, to: 'languages' },
    { src: go, short: 'Go', name: 'Go', why: client, to: 'languages' },
    { src: php, short: 'PHP', name: 'PHP', why: client, to: 'languages' },
    { src: ruby, short: 'Ruby', name: 'Ruby', why: client, to: 'languages' },
    { src: curl, short: 'curl', name: 'HTTP / curl', why: pt.value ? 'a API é HTTP puro' : 'the API is plain HTTP', to: 'languages' },
    { src: apachekafka, short: 'Kafka', name: pt.value ? 'Apache Kafka (tópicos stream)' : 'Apache Kafka (stream topics)', why: compatible, to: 'compatible' },
    { src: rabbitmq, short: 'RabbitMQ', name: 'RabbitMQ (AMQP 0-9-1)', why: compatible, to: 'compatible' },
    { src: queue, short: 'SQS / SNS', name: pt.value ? 'Amazon SQS e SNS' : 'Amazon SQS and SNS', why: compatible, to: 'compatible' },
    { src: tabaCli, short: 'taba-cli', name: 'taba-cli', why: pt.value ? 'interface no terminal' : 'terminal interface', to: 'taba-cli' },
    { src: docker, short: 'Docker', name: 'Docker', why: pt.value ? 'uma imagem só' : 'a single image', to: 'runs-where' },
    { src: kubernetes, short: 'Kubernetes', name: 'Kubernetes', why: pt.value ? 'cluster com autoscaling' : 'cluster with autoscaling', to: 'runs-where' },
    { src: helm, short: 'Helm', name: 'Helm', why: pt.value ? 'chart oficial' : 'official chart', to: 'runs-where' },
    { src: terraform, short: 'Terraform', name: 'Terraform / OpenTofu', why: pt.value ? 'filas como código' : 'queues as code', to: 'runs-where' },
    { src: pulumi, short: 'Pulumi', name: 'Pulumi', why: pt.value ? 'filas como código' : 'queues as code', to: 'runs-where' },
    { src: prometheus, short: 'Prometheus', name: 'Prometheus', why: pt.value ? 'métricas' : 'metrics', to: 'runs-where' },
    { src: opentelemetry, short: 'OpenTelemetry', name: 'OpenTelemetry', why: 'OTLP', to: 'runs-where' },
  ]
})
</script>

<template>
  <div class="taba-hero-logos">
    <a
      v-for="logo in logos"
      :key="logo.name"
      :href="'#' + logo.to"
      :class="['logo', 'to-' + logo.to]"
      :aria-label="`${logo.name}: ${logo.why}`"
    >
      <span class="tile"><img :src="logo.src" alt="" /></span>
      <span class="label">{{ logo.short }}</span>
      <span class="tip"><strong>{{ logo.name }}</strong>{{ logo.why }}</span>
    </a>
  </div>
</template>

<style scoped>
.taba-hero-logos {
  position: relative;
  z-index: 1;
  display: grid;
  grid-template-columns: repeat(5, 76px);
  gap: 12px 10px;
  justify-content: center;
  align-content: center;
  width: 100%;
  height: 100%;
  /* The whole block floats as one, so the rows stay aligned. */
  animation: float 6s ease-in-out infinite;
}
.logo {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  text-decoration: none;
}
.tile {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 60px;
  height: 60px;
  border-radius: 16px;
  background: #fff;
  box-shadow: 0 6px 20px rgba(2, 6, 23, 0.35);
  border: 2px solid transparent;
  transition: transform 0.15s, border-color 0.15s;
}
.tile img {
  width: 36px;
  height: 36px;
}
.label {
  max-width: 76px;
  font-size: 11px;
  font-weight: 600;
  line-height: 1.2;
  text-align: center;
  white-space: nowrap;
  color: var(--vp-c-text-2);
  transition: color 0.15s;
}
/* One colour per group, the same as the section it leads to. */
.logo.to-languages:hover .tile { border-color: #22d3ee; }
.logo.to-compatible:hover .tile { border-color: #fbbf24; }
.logo.to-taba-cli:hover .tile { border-color: #a78bfa; }
.logo.to-runs-where:hover .tile { border-color: #34d399; }
.logo:hover {
  z-index: 2;
}
.logo:hover .tile {
  transform: scale(1.1);
}
.logo:hover .label {
  color: var(--vp-c-text-1);
}
.tip {
  position: absolute;
  bottom: calc(100% + 6px);
  left: 50%;
  transform: translateX(-50%);
  white-space: nowrap;
  padding: 6px 10px;
  border-radius: 8px;
  font-size: 12px;
  line-height: 1.35;
  text-align: center;
  color: var(--vp-c-text-1);
  background: var(--vp-c-bg-elv);
  border: 1px solid var(--vp-c-divider);
  opacity: 0;
  pointer-events: none;
  transition: opacity 0.15s;
}
.tip strong {
  display: block;
}
.logo:hover .tip,
.logo:focus-visible .tip {
  opacity: 1;
}
@keyframes float {
  0%, 100% { translate: 0 0; }
  50% { translate: 0 -6px; }
}
@media (prefers-reduced-motion: reduce) {
  .taba-hero-logos { animation: none; }
}
@media (max-width: 640px) {
  .taba-hero-logos {
    grid-template-columns: repeat(5, 58px);
    gap: 10px 6px;
  }
  .tile { width: 46px; height: 46px; border-radius: 12px; }
  .tile img { width: 28px; height: 28px; }
  .label { font-size: 10px; max-width: 58px; }
}
</style>
