#!/usr/bin/env node
// Gera os gráficos de benchmark da documentação (doc/diagrams/img/<lang>/bench-*.svg) a partir de uma rodada do benchmark
// local. Não passa pelo Archify. A fonte é doc/diagrams/data/bench-results.json, o resumo (summary.json) que o
// bench/report.mjs escreve; ele é versionado, e os SVGs saem dele.
//   node doc/diagrams/scripts/generate-bench.mjs                                # todos os idiomas, do JSON versionado
//   node doc/diagrams/scripts/generate-bench.mjs --from bench/results/<pasta>   # copia o summary.json da rodada e gera
//   node doc/diagrams/scripts/generate-bench.mjs --lang=pt-BR
//   node doc/diagrams/scripts/generate-bench.mjs --set=kafka --from bench/results/<pasta>   # só o conjunto do gateway Kafka
// Cada conjunto (SETS) tem o seu JSON, os seus sistemas, a sua durabilidade e o prefixo dos SVGs; sem --set, gera todos.
// Os textos estão em inglês aqui e passam pela tabela doc/diagrams/i18n/<lang>.json (o que falta fica em inglês, com aviso).
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { SYSTEM_NAMES, barChart, cumulative, lineChart } from '../../../bench/charts.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
// Os conjuntos de gráficos: os brokers da mesma classe (Taba, RabbitMQ e NATS, fsync) e o gateway Kafka (o Taba pelo
// gateway, em tópicos stream, contra o Kafka, durabilidade default). Os sistemas vão na ordem fixa (a cor segue o sistema).
const SETS = {
  brokers: {
    data: 'bench-results.json', systems: ['taba', 'rabbitmq', 'nats'], dur: 'fsync', prefix: 'bench-',
    keyed: 'Taba keeps the order per key (FIFO queue); the RabbitMQ and NATS drivers ignore the key',
  },
  kafka: {
    data: 'bench-results-kafka.json', systems: ['taba-kafka', 'kafka'], dur: 'default', prefix: 'bench-kafka-',
    keyed: 'Both keep the order per key: the key picks the partition',
  },
};
const setArg = process.argv.find((a) => a.startsWith('--set='))?.slice(6);
if (setArg && !SETS[setArg]) { console.error(`conjunto desconhecido: ${setArg} (${Object.keys(SETS).join(', ')})`); process.exit(1); }
const langArg = process.argv.find((a) => a.startsWith('--lang='));
const langs = langArg ? [langArg.slice(7)] : ['en-US', ...readdirSync(resolve(root, 'doc/diagrams/i18n')).filter((f) => f.endsWith('.json')).map((f) => f.slice(0, -5))];

for (const set of setArg ? [setArg] : Object.keys(SETS)) {
const S = SETS[set];
// --from e --without valem só para o conjunto de --set (brokers, se faltar).
const chosen = set === (setArg ?? 'brokers');
const DATA = resolve(root, 'doc/diagrams/data', S.data);
const from = process.argv.indexOf('--from');
if (from > 0 && chosen) {
  const src = resolve(process.argv[from + 1], 'summary.json');
  if (!existsSync(src)) { console.error(`não há ${src}: rode node bench/report.mjs na pasta antes`); process.exit(1); }
  mkdirSync(dirname(DATA), { recursive: true });
  copyFileSync(src, DATA);
  console.log(`dados: ${DATA}`);
}
const data = JSON.parse(readFileSync(DATA, 'utf8'));
// --without nats: tira dos gráficos um sistema que não completou uma medida válida na rodada. Fica gravado no JSON
// (excluded), para a próxima geração sem --from repetir a escolha, e os gráficos dizem quem ficou de fora.
const without = process.argv.indexOf('--without');
if (without > 0 && chosen) {
  data.excluded = process.argv[without + 1].split(',').filter(Boolean);
  writeFileSync(DATA, `${JSON.stringify(data, null, 2)}\n`);
}
const SYSTEMS = S.systems.filter((s) => !(data.excluded ?? []).includes(s));
const DUR = S.dur;
const STEP = data.sampleSeconds ?? 10;

for (const lang of langs) {
  const table = lang === 'en-US' ? {} : JSON.parse(readFileSync(resolve(root, 'doc/diagrams/i18n', `${lang}.json`), 'utf8'));
  const missing = new Set();
  const T = (s) => {
    if (lang === 'en-US') return s;
    if (!(s in table)) missing.add(s);
    return table[s] ?? s;
  };
  const out = resolve(root, 'doc/diagrams/img', lang);
  mkdirSync(out, { recursive: true });
  const write = (file, svg) => { const name = S.prefix + file.slice('bench-'.length); writeFileSync(join(out, name), svg); console.log(`SVG: doc/diagrams/img/${lang}/${name}`); };

  const cell = (workload, system, nodes) => data.cells[workload]?.[DUR]?.[nodes > 1 ? `${system}-x${nodes}` : system];
  const stat = (workload, system, nodes, key) => cell(workload, system, nodes)?.stats?.[key] ?? NaN;
  const present = (workload, nodes) => SYSTEMS.filter((s) => cell(workload, s, nodes));
  const NODES = [[1, T('1 node')], [3, T('3 nodes')]];
  const name = (s) => SYSTEM_NAMES[s];
  const local = T('local run, not representative');
  const machine = data.machine ?? {};
  const left = (data.excluded ?? []).map((s) => SYSTEM_NAMES[s]).join(', ');
  const note = `${T('Same limits for every system')}: ${T('1 node')} ${machine.server_cpus ?? '?'} ${T('cores')} / ${machine.server_memory_gb ?? '?'} GB · ${T('3 nodes')} ${machine.cluster_node_cpus ?? '?'} ${T('cores')} / ${machine.cluster_node_memory_mb ?? '?'} MB ${T('each')} · ${T('durability')}: ${DUR}${left ? ` · ${left}: ${T('no valid measurement')}` : ''}`;
  // A varredura (bench/systems/<sistema>/max-rate-sweep): no lugar da taxa máxima, a célula rate-<n>-1kb de maior taxa
  // que o sistema sustentou (consumiu pelo menos 95 % do que devia).
  const sweptCell = (system, nodes) => {
    let best;
    for (const w of Object.keys(data.cells)) {
      const m = /^rate-(\d+)-1kb$/.exec(w);
      const c = m && cell(w, system, nodes);
      if (c && c.stats?.consume >= 0.95 * Number(m[1]) && !(best?.stats?.consume >= c.stats.consume)) best = c;
    }
    return best;
  };
  const maxCell = (system, nodes) => cell('max-rate-1kb', system, nodes) ?? sweptCell(system, nodes);
  const swept = SYSTEMS.filter((s) => !cell('max-rate-1kb', s, 1) && !cell('max-rate-1kb', s, 3) && NODES.some(([n]) => sweptCell(s, n)));
  // Quem foi varrido e não sustentou nenhuma taxa fica fora das barras, e a nota diz até onde chegou: o maior consumo de
  // 10 s que ele teve em qualquer passo da varredura (NATS com um fsync por mensagem, sync_interval: always).
  const sweepCells = (s) => Object.keys(data.cells).filter((w) => /^rate-\d+-1kb$/.test(w)).flatMap((w) => NODES.map(([n]) => cell(w, s, n)).filter(Boolean));
  const failed = SYSTEMS.filter((s) => !NODES.some(([n]) => maxCell(s, n)) && sweepCells(s).length);
  const peak = (s) => Math.max(0, ...sweepCells(s).flatMap((c) => c.series?.consume ?? []));
  const failedNote = failed.map((s) => `${name(s)}: ${T('fails above')} ~${Math.round(peak(s) / 10) * 10} msg/s, ${T('one fsync per message (sync_interval: always) stalls the server and the client gives up after 2 s')}`).join(' · ');
  const sweptNote = swept.length ? ` · ${swept.map(name).join(', ')}: ${T('highest fixed rate sustained')}` : '';
  const bars = (workload, key) => SYSTEMS.filter((s) => NODES.some(([n]) => cell(workload, s, n)))
    .map((s) => ({ key: s, label: name(s), values: NODES.map(([n]) => stat(workload, s, n, key)) }));
  const maxBars = (key) => SYSTEMS.filter((s) => NODES.some(([n]) => maxCell(s, n)))
    .map((s) => ({ key: s, label: name(s), values: NODES.map(([n]) => maxCell(s, n)?.stats?.[key] ?? NaN) }));

  // 1. Vazão máxima, um nó e três.
  if (data.cells['max-rate-1kb']) {
    write('bench-throughput.svg', barChart({
      title: T('Maximum throughput, 1 KB messages'), subtitle: `${T('messages consumed and acknowledged per second')} · ${local}`,
      unit: 'msg/s', categories: NODES.map(([, l]) => l), series: maxBars('consume'), note: [note + sweptNote, failedNote],
    }));
    // 2. Linha do tempo: publicado e consumido, e o acumulado.
    for (const [n, where] of NODES) {
      const systems = present('max-rate-1kb', n);
      if (!systems.length) continue;
      write(`bench-timeline-${n}.svg`, lineChart({
        title: `${T('Messages per second over time')}, ${where}`, subtitle: `${T('maximum rate; consumed (solid) and published (dashed)')} · ${local}`,
        unit: 'msg/s', xLabel: T('seconds of the measured phase'), note: [note, failedNote],
        series: systems.flatMap((s) => [
          { key: s, label: `${name(s)} ${T('published')}`, values: cell('max-rate-1kb', s, n).series.publish, step: STEP, dash: true },
          { key: s, label: `${name(s)} ${T('consumed')}`, endLabel: name(s), values: cell('max-rate-1kb', s, n).series.consume, step: STEP },
        ]),
        legend: [
          ...systems.map((s) => ({ key: s, label: name(s), line: true })),
          { label: T('published'), dash: true }, { label: T('consumed'), line: true },
        ],
      }));
      write(`bench-processed-${n}.svg`, lineChart({
        title: `${T('Messages processed over time')}, ${where}`, subtitle: `${T('total consumed and acknowledged since the start, maximum rate')} · ${local}`,
        unit: T('messages'), xLabel: T('seconds of the measured phase'), note: [note, failedNote],
        series: systems.map((s) => ({ key: s, label: name(s), values: cumulative(cell('max-rate-1kb', s, 1 * n).series.consume, STEP), step: STEP })),
      }));
    }
    // 3. Eficiência: mensagens por núcleo de CPU.
    write('bench-efficiency.svg', barChart({
      title: T('Messages per CPU core'), subtitle: `${T('maximum rate; consumed per second divided by the average cores the server used')} · ${local}`,
      unit: T('msg/s per core'), categories: NODES.map(([, l]) => l), series: maxBars('perCore'), note: [note + sweptNote, failedNote],
    }));
  }
  // 4. Latência a taxa fixa.
  if (data.cells['simple-1kb']) {
    const cats = NODES.flatMap(([n, l]) => [[n, 'p50', `p50 · ${l}`], [n, 'p99', `p99 · ${l}`]]);
    write('bench-latency.svg', barChart({
      title: T('End-to-end latency at 10,000 msg/s'), subtitle: `${T('from publish to delivery, lower is better')} · ${local}`,
      unit: 'ms', categories: cats.map(([, , l]) => l), note: [note, failedNote],
      series: SYSTEMS.filter((s) => !failed.includes(s)).map((s) => ({ key: s, label: name(s), values: cats.map(([n, k]) => stat('simple-1kb', s, n, k)) })),
    }));
  }
  // 4b. Latência no fan-out (cada mensagem entregue a todas as assinaturas).
  if (data.cells['fanout-1kb']) {
    const cats = NODES.flatMap(([n, l]) => [[n, 'p50', `p50 · ${l}`], [n, 'p99', `p99 · ${l}`]]);
    write('bench-fanout.svg', barChart({
      title: T('End-to-end latency, fan-out to 5 subscriptions'), subtitle: `${T('5,000 msg/s published, each delivered to every subscription, lower is better')} · ${local}`,
      unit: 'ms', categories: cats.map(([, , l]) => l), note,
      series: SYSTEMS.map((s) => ({ key: s, label: name(s), values: cats.map(([n, k]) => stat('fanout-1kb', s, n, k)) })),
    }));
  }
  // 5. Leitura de um backlog de 1 GB.
  if (data.cells['backlog-1kb']) {
    write('bench-backlog.svg', barChart({
      title: T('Reading a 1 GB backlog'), subtitle: `${T('messages consumed and acknowledged per second while the backlog lasts')} · ${local}`,
      unit: 'msg/s', categories: NODES.map(([, l]) => l), series: bars('backlog-1kb', 'drain'), note,
    }));
  }
  // 6. Ordem por chave.
  if (data.cells['keyed-1kb']) {
    write('bench-keyed.svg', barChart({
      title: T('Ordered by key, 16 keys at 10,000 msg/s'), subtitle: `${T('messages consumed per second')} · ${local}`,
      unit: 'msg/s', categories: NODES.map(([, l]) => l), series: bars('keyed-1kb', 'consume'),
      note: T(S.keyed),
    }));
  }
  // 7. Queda de um nó.
  if (data.cells['failover-1kb']) {
    const systems = present('failover-1kb', 3);
    const events = systems.flatMap((s) => cell('failover-1kb', s, 3).events ?? []);
    const at = (action) => { const e = events.filter((x) => x.action === action).map((x) => x.at); return e.length ? Math.round(e.reduce((a, b) => a + b, 0) / e.length) : null; };
    const markers = [['kill', T('node killed')], ['start', T('node back')]].filter(([a]) => at(a) !== null).map(([a, l]) => ({ at: at(a), label: l }));
    write('bench-failover.svg', lineChart({
      title: T('A node is killed under load, 3 nodes'), subtitle: `${T('5,000 msg/s published; messages consumed per second')} · ${local}`,
      unit: 'msg/s', xLabel: T('seconds of the measured phase'), markers, note,
      series: systems.map((s) => ({ key: s, label: name(s), values: cell('failover-1kb', s, 3).series.consume, step: STEP })),
    }));
  }
  // 8. Memória parada e sob carga.
  if (data.startup && Object.keys(data.startup).length) {
    const idle = (s, n) => data.startup[n > 1 ? `${s}-x${n}` : s]?.idleMb ?? NaN;
    const cats = NODES.flatMap(([n, l]) => [[n, 'idle', `${T('at rest')} · ${l}`], [n, 'load', `${T('maximum rate')} · ${l}`]]);
    write('bench-memory.svg', barChart({
      title: T('Server memory'), subtitle: `${T('sum of every node, at rest and the peak at maximum rate')} · ${local}`,
      unit: 'MB', categories: cats.map(([, , l]) => l), note,
      series: SYSTEMS.map((s) => ({ key: s, label: name(s), values: cats.map(([n, k]) => (k === 'idle' ? idle(s, n) : stat('max-rate-1kb', s, n, 'mem'))) })),
    }));
  }
  if (missing.size) console.warn(`aviso: ${missing.size} texto(s) sem tradução em ${lang}: ${[...missing].join(' | ')}`);
}
}
