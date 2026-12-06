#!/usr/bin/env node
// Draws the performance overview of the README (doc/diagrams/img/<lang>/bench-overview.svg): the same six bar cards and
// four highlights as the Performance section of the site's home (site/pages/<lang>/index.md), as one SVG, because
// GitHub does not apply the site's CSS. Not drawn by Archify.
//   node doc/diagrams/scripts/generate-perf.mjs              # every language
//   node doc/diagrams/scripts/generate-perf.mjs --lang=pt-BR
// The numbers are the ones of the home (doc 38: Taba and Kafka from the Kafka gateway run of 2026-12-05, RabbitMQ from
// the AMQP gateway run of 2026-12-03, one node with 4 cores and 3 GB): change them here and there together.
// The texts are in English here and go through doc/diagrams/i18n/<lang>.json (a missing one stays in English, with a
// warning).
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const langArg = process.argv.find((a) => a.startsWith('--lang='));
const langs = langArg
  ? [langArg.slice(7)]
  : ['en-US', ...readdirSync(resolve(root, 'doc/diagrams/i18n')).filter((f) => f.endsWith('.json')).map((f) => f.slice(0, -5))];

const SYSTEMS = ['Taba', 'Kafka', 'RabbitMQ'];
// kind: how the value is written (thousands, ms, cores, MB, s).
const CARDS = [
  { title: 'Maximum throughput', sub: 'messages per second · higher is better', kind: 'k', values: [141, 182, 13.9] },
  { title: 'Latency at 10,000 msg/s', sub: 'p50 · lower is better', kind: 'ms', values: [1, 2, 612] },
  { title: 'CPU at 10,000 msg/s', sub: 'cores in use, average · lower is better', kind: 'cores', values: [0.43, 1.48, 2.5] },
  { title: 'Memory at rest', sub: 'after starting, no load · lower is better', kind: 'MB', values: [22, 271, 199] },
  { title: 'Peak memory at 10,000 msg/s', sub: 'highest in the run · lower is better', kind: 'MB', values: [135, 1323, 958] },
  { title: 'Startup time of a node', sub: 'from start to healthy · lower is better', kind: 's', values: [3, 19, 13] },
];
const CHIPS = [
  ['3 to 6×', 'less CPU'],
  ['7 to 10×', 'less peak memory'],
  ['3 s', 'to start a node'],
  ['10×', "RabbitMQ's throughput"],
];

const W = 1080;
const PAD = 24;
const GAP = 16;
const CARD_W = (W - 2 * PAD - 2 * GAP) / 3;
const CARD_H = 172;
const CHIP_H = 92;
const CHIPS_Y = PAD + 2 * CARD_H + GAP + 28;
const H = CHIPS_Y + CHIP_H + PAD;
const FONT = "-apple-system, 'Segoe UI', Helvetica, Arial, sans-serif";

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

for (const lang of langs) {
  const table = lang === 'en-US' ? {} : JSON.parse(readFileSync(resolve(root, 'doc/diagrams/i18n', `${lang}.json`), 'utf8'));
  const missing = new Set();
  const T = (s) => {
    if (lang === 'en-US') return s;
    if (!(s in table)) missing.add(s);
    return table[s] ?? s;
  };
  const num = (n, digits = 0) =>
    new Intl.NumberFormat(lang, { minimumFractionDigits: digits, maximumFractionDigits: digits }).format(n);
  const value = (kind, v) => {
    switch (kind) {
      case 'k': return `${num(v, Number.isInteger(v) ? 0 : 1)}${lang === 'en-US' ? 'k' : T('k (thousand)')}`;
      case 'cores': return num(v, 2);
      default: return `${num(v)} ${kind}`;
    }
  };

  const parts = [];
  CARDS.forEach((card, i) => {
    const x = PAD + (i % 3) * (CARD_W + GAP);
    const y = PAD + Math.floor(i / 3) * (CARD_H + GAP);
    const max = Math.max(...card.values);
    parts.push(`<rect x="${x}" y="${y}" width="${CARD_W}" height="${CARD_H}" rx="14" fill="#0b1220" stroke="#1e293b"/>`);
    parts.push(`<text x="${x + 20}" y="${y + 34}" font-size="17" font-weight="700" fill="#f1f5f9">${esc(T(card.title))}</text>`);
    parts.push(`<text x="${x + 20}" y="${y + 54}" font-size="12" fill="#94a3b8">${esc(T(card.sub))}</text>`);
    const trackX = x + 104;
    const trackW = CARD_W - 104 - 92;
    card.values.forEach((v, j) => {
      const rowY = y + 78 + j * 30;
      const taba = j === 0;
      const w = Math.max(4, (v / max) * trackW);
      const color = taba ? '#22d3ee' : '#cbd5e1';
      const weight = taba ? 800 : 600;
      parts.push(`<text x="${x + 20}" y="${rowY + 15}" font-size="14" font-weight="${weight}" fill="${color}">${SYSTEMS[j]}</text>`);
      parts.push(`<rect x="${trackX}" y="${rowY}" width="${trackW}" height="20" rx="5" fill="#94a3b8" fill-opacity="0.14"/>`);
      parts.push(`<rect x="${trackX}" y="${rowY}" width="${w.toFixed(1)}" height="20" rx="5" fill="${taba ? 'url(#taba)' : '#64748b'}"/>`);
      parts.push(`<text x="${x + CARD_W - 20}" y="${rowY + 15}" font-size="14" font-weight="${weight}" fill="${color}" text-anchor="end">${esc(value(card.kind, v))}</text>`);
    });
  });
  const chipW = (W - 2 * PAD - 3 * GAP) / 4;
  CHIPS.forEach(([big, small], i) => {
    const x = PAD + i * (chipW + GAP);
    const cx = x + chipW / 2;
    parts.push(`<rect x="${x}" y="${CHIPS_Y}" width="${chipW}" height="${CHIP_H}" rx="12" fill="#0b1220"/>`);
    parts.push(`<text x="${cx}" y="${CHIPS_Y + 46}" font-size="30" font-weight="800" fill="url(#chip)" text-anchor="middle">${esc(T(big))}</text>`);
    parts.push(`<text x="${cx}" y="${CHIPS_Y + 72}" font-size="14" fill="#94a3b8" text-anchor="middle">${esc(T(small))}</text>`);
  });

  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" font-family="${FONT}">
<defs>
<linearGradient id="taba" x1="0" x2="1" y1="0" y2="0"><stop offset="0" stop-color="#22d3ee"/><stop offset="1" stop-color="#a78bfa"/></linearGradient>
<linearGradient id="chip" x1="0" x2="1" y1="0" y2="0"><stop offset="0.2" stop-color="#22d3ee"/><stop offset="0.8" stop-color="#a78bfa"/></linearGradient>
</defs>
<rect width="${W}" height="${H}" rx="16" fill="#020617"/>
${parts.join('\n')}
</svg>
`;
  const out = resolve(root, 'doc/diagrams/img', lang);
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, 'bench-overview.svg'), svg);
  console.log(`SVG: doc/diagrams/img/${lang}/bench-overview.svg`);
  if (missing.size) console.warn(`${lang}: missing in i18n/${lang}.json: ${[...missing].map((s) => JSON.stringify(s)).join(', ')}`);
}
