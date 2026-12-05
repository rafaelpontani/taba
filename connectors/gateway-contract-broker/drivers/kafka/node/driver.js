// The Kafka driver of the broker gateway contract tests in Node.js (connectors/gateway-contract-broker/README.md): reads
// the scenario files and runs each line through kafkajs, the way an application would. Prints one `RESULT` line per
// scenario line and a `SUMMARY`.
//
//   node driver.js --uri kafka://host:9092 --prefix P --lang node --variant current --cred ok=user:password
//                  [--prev LANG] --scenario FILE...
'use strict';

const fs = require('fs');
const path = require('path');
const { Kafka, CompressionTypes, logLevel } = require('kafkajs');

const TIMEOUT = 15000;
const ARGS = { cred: {}, scenario: [] };

class OpError extends Error {
  constructor(name) {
    super(name);
    this.kafkaName = name;
  }
}
class Unreachable extends Error {}

function parseArgs(argv) {
  for (let i = 0; i < argv.length; i += 2) {
    const key = argv[i].slice(2);
    const value = argv[i + 1] || '';
    if (key === 'cred') {
      const [name, userpass] = [value.slice(0, value.indexOf('=')), value.slice(value.indexOf('=') + 1)];
      const colon = userpass.indexOf(':');
      ARGS.cred[name] = [userpass.slice(0, colon), userpass.slice(colon + 1)];
    } else if (key === 'scenario') ARGS.scenario.push(value);
    else ARGS[key] = value;
  }
}

let kafka;
function client() {
  if (!kafka) {
    const [username, password] = ARGS.cred.ok;
    kafka = new Kafka({
      clientId: 'gb-driver',
      brokers: [ARGS.uri.split('://')[1]],
      sasl: { mechanism: 'plain', username, password },
      ssl: false,
      connectionTimeout: 5000,
      requestTimeout: TIMEOUT,
      retry: { retries: 3, initialRetryTime: 200 },
      logLevel: logLevel.NOTHING,
    });
  }
  return kafka;
}

// The Kafka name of a client error (kafkajs keeps it in `type`, sometimes on a wrapped error).
function errorName(e) {
  let cur = e;
  for (let depth = 0; cur && depth < 5; depth++) {
    if (/Connection|ECONNREFUSED|ENOTFOUND/.test(cur.name + ' ' + cur.message) && !cur.type) throw new Unreachable(cur.name);
    if (cur.type && /^[A-Z_]+$/.test(cur.type)) return cur.type;
    if (Array.isArray(cur.errors) && cur.errors.length) cur = cur.errors[0];
    else cur = cur.originalError || cur.cause;
  }
  return e.name;
}

async function guard(fn) {
  try {
    return await fn();
  } catch (e) {
    if (e instanceof OpError || e instanceof Unreachable) throw e;
    throw new OpError(errorName(e));
  }
}

let admin;
async function adminClient() {
  if (!admin) {
    admin = client().admin();
    await admin.connect();
  }
  return admin;
}

const producers = {};
// One producer per topic: a kafkajs producer keeps every topic it wrote to in its metadata, and once one of them is
// deleted every later send fails with UNKNOWN_TOPIC_OR_PARTITION.
async function producer(topic, compression) {
  const key = `${topic}/${compression || 'none'}`;
  if (!producers[key]) {
    producers[key] = client().producer({ allowAutoTopicCreation: false, retry: { retries: 10, initialRetryTime: 200 } });
    await producers[key].connect();
  }
  return producers[key];
}

const text = (b) => (b === null || b === undefined ? '-' : b.toString('utf8'));
let fetchGroups = 0;

const OPS = {
  async createTopic(f) {
    const configEntries = (f.config || '').split(',').filter(Boolean).map((pair) => {
      const i = pair.indexOf(':');
      return { name: pair.slice(0, i), value: pair.slice(i + 1) };
    });
    const created = await guard(async () => (await adminClient()).createTopics({
      topics: [{ topic: f.name, numPartitions: Number(f.partitions), replicationFactor: 1, configEntries }],
      timeout: TIMEOUT,
    }));
    // kafkajs answers `false` instead of raising TOPIC_ALREADY_EXISTS.
    if (created === false) throw new OpError('TOPIC_ALREADY_EXISTS');
    return {};
  },
  async describeTopic(f) {
    const meta = await guard(async () => (await adminClient()).fetchTopicMetadata({ topics: [f.name] }));
    return { partitions: String(meta.topics[0].partitions.length) };
  },
  async createPartitions(f) {
    await guard(async () => (await adminClient()).createPartitions({
      topicPartitions: [{ topic: f.name, count: Number(f.count) }], timeout: TIMEOUT,
    }));
    return {};
  },
  async deleteTopic(f) {
    await guard(async () => (await adminClient()).deleteTopics({ topics: [f.name], timeout: TIMEOUT }));
    return {};
  },
  async produce(f) {
    const headers = {};
    for (const pair of (f.headers || '').split(',').filter(Boolean)) {
      const i = pair.indexOf(':');
      headers[pair.slice(0, i)] = pair.slice(i + 1);
    }
    const compression = f.compression === 'gzip' ? CompressionTypes.GZIP : CompressionTypes.None;
    const result = await guard(async () => (await producer(f.topic, f.compression)).send({
      topic: f.topic,
      acks: -1,
      timeout: TIMEOUT,
      compression,
      messages: [{
        key: f.key === undefined ? null : f.key,
        value: Buffer.from(decodeURIComponent(f.value), 'utf8'),
        headers,
        partition: Number(f.partition),
      }],
    }));
    return { offset: String(result[0].baseOffset) };
  },
  // kafkajs has no consumer without a group: a group of its own, positioned with seek.
  async fetch(f) {
    const partition = Number(f.partition);
    const count = Number(f.count);
    const records = [];
    fetchGroups += 1;
    const consumer = client().consumer({ groupId: `${ARGS.prefix}-fetch-${fetchGroups}`, retry: { retries: 3 } });
    try {
      await guard(async () => {
        await consumer.connect();
        await consumer.subscribe({ topic: f.topic, fromBeginning: true });
        let done;
        const finished = new Promise((resolve) => { done = resolve; });
        await consumer.run({
          autoCommit: false,
          eachMessage: async ({ partition: p, message }) => {
            if (p !== partition || Number(message.offset) < Number(f.offset) || records.length >= count) return;
            records.push(message);
            if (records.length >= count) done();
          },
        });
        consumer.seek({ topic: f.topic, partition, offset: f.offset });
        await Promise.race([finished, new Promise((resolve) => setTimeout(resolve, TIMEOUT))]);
      });
    } finally {
      await consumer.disconnect().catch(() => {});
    }
    const last = records[records.length - 1];
    return {
      values: records.map((r) => text(r.value)).join(','),
      keys: records.map((r) => text(r.key)).join(','),
      headers: last ? Object.entries(last.headers || {}).map(([k, v]) => `${k}:${text(v)}`).join(',') : '',
    };
  },
  async listOffset(f) {
    const offsets = await guard(async () => (await adminClient()).fetchTopicOffsets(f.topic));
    const p = offsets.find((o) => o.partition === Number(f.partition));
    return { offset: String(f.at === 'earliest' ? p.low : p.high) };
  },
  async groupConsume(f) {
    const count = Number(f.count);
    const values = [];
    const next = {};
    const consumer = client().consumer({ groupId: f.group, retry: { retries: 3 } });
    try {
      await guard(async () => {
        await consumer.connect();
        await consumer.subscribe({ topic: f.topic, fromBeginning: true });
        let done;
        const finished = new Promise((resolve) => { done = resolve; });
        await consumer.run({
          autoCommit: false,
          eachMessage: async ({ partition, message }) => {
            if (values.length >= count) return;
            values.push(text(message.value));
            next[partition] = String(Number(message.offset) + 1);
            if (values.length >= count) done();
          },
        });
        await Promise.race([finished, new Promise((resolve) => setTimeout(resolve, 2 * TIMEOUT))]);
        await consumer.commitOffsets(Object.entries(next).map(([p, offset]) => ({ topic: f.topic, partition: Number(p), offset })));
      });
    } finally {
      await consumer.disconnect().catch(() => {});
    }
    return { values: values.sort().join(',') };
  },
  async committed(f) {
    const groups = await guard(async () => (await adminClient()).fetchOffsets({ groupId: f.group, topics: [f.topic] }));
    const p = groups[0].partitions.find((x) => x.partition === Number(f.partition));
    return { offset: String(p ? p.offset : -1) };
  },
};
// Metadata travels to the other parts of a cluster: a describe after a create or a delete may see the old state for a moment.
const EVENTUAL = new Set(['describeTopic']);

const substitute = (s) => s.split('{p}').join(ARGS.prefix).split('{lang}').join(ARGS.lang).split('{prev}').join(ARGS.prev || '');
function fields(tokens) {
  const out = {};
  for (const t of tokens) {
    const i = t.indexOf('=');
    out[t.slice(0, i)] = t.slice(i + 1);
  }
  return out;
}
function compare(op, expected, got) {
  for (const [k, raw] of Object.entries(expected)) {
    let want = decodeURIComponent(raw);
    if (op === 'groupConsume' && k === 'values') want = want.split(',').sort().join(',');
    if (got[k] !== want) return `${k}: expected '${want}', got '${got[k]}'`;
  }
  return null;
}

async function runLine(op, f, expected) {
  const wantError = expected.error;
  delete expected.error;
  const deadline = Date.now() + (EVENTUAL.has(op) ? 60000 : 0);
  for (;;) {
    let detail;
    try {
      const got = await OPS[op](f);
      detail = wantError ? `expected error ${wantError}, it succeeded` : compare(op, expected, got);
    } catch (e) {
      if (!(e instanceof OpError)) throw e;
      detail = e.kafkaName === wantError ? null : `error ${e.kafkaName}`;
    }
    if (detail === null || Date.now() >= deadline) return detail === null ? ['PASS', ''] : ['FAIL', detail];
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
}

async function runFile(file, total) {
  const name = path.basename(file);
  const lines = fs.readFileSync(file, 'utf8').split(/\r?\n/);
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].trim();
    if (!line || line.startsWith('#')) continue;
    const [left, right = ''] = substitute(line).split(' => ');
    const tokens = left.split(/\s+/);
    const op = tokens[0];
    let status;
    let detail;
    try {
      [status, detail] = await runLine(op, fields(tokens.slice(1)), fields(right.split(/\s+/).filter(Boolean)));
    } catch (e) {
      if (e instanceof Unreachable) [status, detail] = ['CONNECT', e.message];
      else [status, detail] = ['FAIL', `${e.name}: ${e.message}`];
    }
    total[status] += 1;
    console.log(`RESULT ${status} ${name}:${i + 1} ${op}${detail ? ` :: ${detail}` : ''}`);
  }
}

(async () => {
  parseArgs(process.argv.slice(2));
  const total = { PASS: 0, FAIL: 0, CONNECT: 0 };
  for (const file of ARGS.scenario) await runFile(file, total);
  const version = require('kafkajs/package.json').version;
  console.log(`SUMMARY lang=${ARGS.lang} variant=${ARGS.variant || ''} client=kafkajs-${version} pass=${total.PASS} fail=${total.FAIL} connect=${total.CONNECT}`);
  process.exit(0);
})();
