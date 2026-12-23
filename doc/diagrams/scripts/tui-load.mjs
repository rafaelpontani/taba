#!/usr/bin/env node
// Gera carga num cluster Taba para as capturas da TUI (capture-tui.sh): cria alguns tópicos e
// publica/consome com ritmos que variam no tempo, para os gráficos da fila mostrarem a
// profundidade subindo e descendo. Não é benchmark: o ritmo é fixo de propósito.
//
//   node doc/diagrams/scripts/tui-load.mjs --url http://localhost:8080 --token-file ./root-token --seconds 300
//
// Sem dependências (Node 22: fetch nativo).

import { readFileSync } from 'node:fs';

const args = Object.fromEntries(
  process.argv.slice(2).reduce((acc, a, i, all) => (a.startsWith('--') ? [...acc, [a.slice(2), all[i + 1]]] : acc), []),
);
const URL_BASE = args.url ?? process.env.TABA_URL ?? 'http://localhost:8080';
const TOKEN = args['token-file'] ? readFileSync(args['token-file'], 'utf8').trim() : process.env.TABA_TOKEN ?? '';
const SECONDS = Number(args.seconds ?? 300);
const TICK_MS = 100;

const headers = TOKEN ? { Authorization: `Bearer ${TOKEN}` } : {};

async function call(method, path, body) {
  const res = await fetch(URL_BASE + path, {
    method,
    headers: body === undefined ? headers : { ...headers, 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await res.text();
  return { status: res.status, json: text ? safeJson(text) : null };
}

function safeJson(text) {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

// Tópicos da demonstração. `pub` e `con` são mensagens por segundo em função do tempo t (s):
// produtor e consumidor fora de fase, para a fila acumular e depois ser drenada.
const QUEUES = [
  { name: 'orders', fifo: false, pub: (t) => 150 + 100 * Math.sin(t / 30), con: (t) => 150 + 100 * Math.sin(t / 30 - 1.6) },
  { name: 'payments', fifo: true, pub: (t) => 40 + 25 * Math.sin(t / 20), con: () => 40 },
  { name: 'invoices', fifo: false, pub: (t) => (Math.floor(t / 45) % 2 === 0 ? 80 : 5), con: () => 40 },
  { name: 'emails', fifo: false, pub: () => 20, con: () => 20 },
];
const DISTRIBUTOR = { name: 'events', prefixes: ['events-'] };
const FANOUT = ['events-audit', 'events-billing'];
// A stream of clicks with 6 partitions, keyed by user, read by two consumer groups: billing keeps up; analytics reads
// only 2 s of every 6 s, so it falls behind, its lag grows in the chart and the newest records of the TUI are
// "pending" for it.
const clicks = (t) => 30 + 15 * Math.sin(t / 25);
const STREAM = {
  name: 'clicks',
  partitions: 6,
  pub: clicks,
  groups: [
    { name: 'billing', con: clicks },
    { name: 'analytics', con: (t) => (t % 6 < 2 ? clicks(t) : 0) },
  ],
};

async function create(body) {
  const r = await call('POST', '/topics', body);
  if (r.status !== 201 && r.status !== 409) throw new Error(`criar ${body.name}: ${r.status} ${JSON.stringify(r.json)}`);
}

async function setup() {
  for (const q of QUEUES) await create({ name: q.name, type: 'queue', fifo: q.fifo, tags: { team: 'demo' } });
  for (const name of FANOUT) await create({ name, type: 'queue' });
  await create({ name: DISTRIBUTOR.name, type: 'distributor', prefixes: DISTRIBUTOR.prefixes });
  await create({ name: STREAM.name, type: 'stream', partitions: STREAM.partitions, tags: { team: 'demo' } });
  // reservations is only filled: the captures read it by hand to put a transaction together.
  for (const name of ['checkout', 'shipments', 'reservations']) await create({ name, type: 'queue', tags: { team: 'demo' } });
  for (let n = 1; n <= 20; n++) await call('POST', '/topics/reservations/messages', { reservation: n, seats: 1 + (n % 4) });
}

const PAGES = ['/', '/pricing', '/checkout', '/docs', '/blog'];
// A record of the stream: the key (groupId) picks the partition, and two headers go with it.
async function publishClick() {
  const n = ++seq;
  const user = `user-${n % 40}`;
  const headers = encodeURIComponent(JSON.stringify({ source: n % 3 ? 'web' : 'app', trace: `t-${n}` }));
  const path = `/topics/${STREAM.name}/messages?groupId=${user}&headers=${headers}`;
  const r = await call('POST', path, { user, page: PAGES[n % PAGES.length], n });
  if (r.status === 201 || r.status === 200) counts.published++;
  else counts.failed[r.status] = (counts.failed[r.status] ?? 0) + 1;
}

// One read as the only member of a group, committing what it delivered.
async function readAsGroup(group, max) {
  const query = `consumerGroup=${group}&consumerId=${group}-1&autoCommit=true&maxMessages=${Math.min(500, Math.max(1, max))}`;
  const r = await call('GET', `/topics/${STREAM.name}/messages?${query}`);
  const n = r.json?.messages?.length ?? 0;
  counts.consumed += n;
  return n;
}

// One with an id that is known (`--aborted <id>`), to be opened on the screen: its second message has a receipt that is
// not valid, so nothing of it happens.
async function abortedOne(id) {
  const r = await call('GET', '/topics/reservations/messages?maxMessages=2&visibilityTimeout=5');
  const settle = (r.json?.messages ?? []).map((m, i) => ({
    topic: 'reservations', id: m.id, receiptToken: i === 0 ? m.receiptToken : 'late', action: i === 0 ? 'ack' : 'release',
  }));
  await call('POST', '/transactions', { id, settle, publish: [{ topic: 'shipments', body: { shipment: 1 } }] });
}

// One order of the checkout becomes a shipment in a transaction; one in ten has a receipt that is not valid, and is aborted.
async function ship() {
  await call('POST', '/topics/checkout/messages', { order: ++seq });
  const r = await call('GET', '/topics/checkout/messages?maxMessages=1&visibilityTimeout=5');
  for (const m of r.json?.messages ?? []) {
    const receiptToken = seq % 10 ? m.receiptToken : 'not-valid';
    await call('POST', '/transactions', {
      settle: [{ topic: 'checkout', id: m.id, receiptToken }],
      publish: [{ topic: 'shipments', body: { shipmentOf: m.body } }],
    });
  }
}

let seq = 0;
const counts = { published: 0, consumed: 0, failed: {} };
async function publish(q) {
  const n = ++seq;
  const query = q.fifo ? `?groupId=customer-${n % 7}` : '';
  const r = await call('POST', `/topics/${q.name}/messages${query}`, { id: n, kind: q.name, amount: (n * 37) % 1000 });
  if (r.status === 201 || r.status === 200) counts.published++; // 200: duplicata FIFO de uma execução anterior
  else counts.failed[r.status] = (counts.failed[r.status] ?? 0) + 1;
}

async function consume(name, max) {
  const r = await call('GET', `/topics/${name}/messages?maxMessages=${Math.min(10, Math.max(1, max))}&visibilityTimeout=30`);
  const messages = r.json?.messages ?? [];
  await Promise.all(
    messages.map((m) => call('DELETE', `/topics/${name}/messages/${m.id}?receiptToken=${encodeURIComponent(m.receiptToken)}`)),
  );
  counts.consumed += messages.length;
  return messages.length;
}

// Cada ritmo roda no seu próprio laço (um produtor lento não segura os outros): a cada tique
// acumula a fração de mensagens que o ritmo pede e envia as inteiras.
async function pace(rateAt, act, start) {
  let debt = 0;
  while ((Date.now() - start) / 1000 < SECONDS) {
    const tick = Date.now();
    debt += (rateAt((tick - start) / 1000) * TICK_MS) / 1000;
    const n = Math.floor(debt);
    debt -= n;
    if (n > 0) await act(n).catch((e) => console.error(e.message));
    const left = TICK_MS - (Date.now() - tick);
    if (left > 0) await new Promise((r) => setTimeout(r, left));
  }
}

async function main() {
  await setup();
  const start = Date.now();
  const many = (n, f) => Promise.all(Array.from({ length: n }, f));
  const drain = (name) => async (n) => {
    while (n > 0) n -= Math.max(1, await consume(name, n));
  };
  const workers = [];
  for (const q of QUEUES) {
    workers.push(pace(q.pub, (n) => many(n, () => publish(q)), start));
    workers.push(pace(q.con, drain(q.name), start));
  }
  workers.push(pace(() => 15, (n) => many(n, () => call('POST', `/topics/${DISTRIBUTOR.name}/messages`, { event: 'signup', n: ++seq })), start));
  for (const name of FANOUT) workers.push(pace(() => 14, drain(name), start));
  workers.push(pace(STREAM.pub, (n) => many(n, publishClick), start));
  for (const g of STREAM.groups) workers.push(pace(g.con, (n) => readAsGroup(g.name, n), start));

  workers.push(pace((t) => 6 + 4 * Math.sin(t / 25), (n) => many(n, ship), start));
  workers.push(pace(() => 12, drain('shipments'), start));

  if (args.aborted) await abortedOne(args.aborted);
  console.log(`carga em ${URL_BASE} por ${SECONDS}s`);
  const report = setInterval(() => {
    const t = (Date.now() - start) / 1000;
    console.log(`${t.toFixed(0)}s publicadas=${counts.published} consumidas=${counts.consumed} falhas=${JSON.stringify(counts.failed)}`);
  }, 10000);
  await Promise.all(workers);
  clearInterval(report);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
