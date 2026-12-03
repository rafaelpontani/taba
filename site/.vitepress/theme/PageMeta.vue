<script setup lang="ts">
// The metadata block every file of doc/ starts with, shown discreetly above the page: the status, when it was last
// checked against the code, and the code it describes (links to GitHub). The keys are in each folder's language
// (status / verified-on / sources in en-US, status / verificado-em / fontes in pt-BR).
import { computed } from 'vue'
import { useData } from 'vitepress'

const { frontmatter, lang } = useData()
const pt = computed(() => lang.value === 'pt-BR')
const status = computed(() => String(frontmatter.value.status ?? ''))
const partial = computed(() => ['partial', 'parcial'].includes(status.value))
const verified = computed(() => frontmatter.value['verified-on'] ?? frontmatter.value['verificado-em'])
const sources = computed<string[]>(() => {
  const value = frontmatter.value.sources ?? frontmatter.value.fontes
  return Array.isArray(value) ? value.map(String) : []
})
const link = (source: string) =>
  'https://github.com/rafaelpontani/taba/' + (/\.[a-z]+$/i.test(source) ? 'blob' : 'tree') + '/main/' + source
</script>

<template>
  <div v-if="status" class="taba-meta">
    <span :class="['status', { partial }]">{{ status }}</span>
    <span v-if="verified">{{ pt ? 'verificado no código em' : 'checked against the code on' }} <code>{{ verified }}</code></span>
    <details v-if="sources.length">
      <summary>{{ pt ? 'Fontes no código' : 'Sources in the code' }} ({{ sources.length }})</summary>
      <ul>
        <li v-for="source in sources" :key="source">
          <a :href="link(source)" target="_blank" rel="noreferrer"><code>{{ source }}</code></a>
        </li>
      </ul>
    </details>
  </div>
</template>
