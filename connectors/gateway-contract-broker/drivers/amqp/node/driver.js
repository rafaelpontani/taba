'use strict';
// The Node driver of the broker gateway contract tests (connectors/gateway-contract-broker/README.md): reads the scenario
// files and runs each line through amqplib, the way an application would. Prints one `RESULT` line per scenario line.
//
//   node driver.js --uri amqp://user:password@host:5672 --cred name=user:password ... \
//       --prefix gb-node-0101 --lang node --variant current --scenario file.scn ...

const fs = require('fs');
const net = require('net');
const path = require('path');
const amqp = require('amqplib');
// amqplib 2 exports no package.json: the version is read from the installed package.
const clientVersion = JSON.parse(fs.readFileSync(path.join(path.dirname(require.resolve('amqplib')), 'package.json'), 'utf8')).version;

function parseArgs(argv) {
  const out = { scenario: [], cred: [] };
  for (let i = 0; i < argv.length; i += 2) {
    const key = argv[i].slice(2);
    if (Array.isArray(out[key])) out[key].push(argv[i + 1]);
    else out[key] = argv[i + 1];
  }
  return out;
}

const ARGS = parseArgs(process.argv.slice(2));
const URI = new URL(ARGS.uri);
const CREDS = {};
for (const item of ARGS.cred) {
  const at = item.indexOf('=');
  const pair = item.slice(at + 1);
  const colon = pair.indexOf(':');
  CREDS[item.slice(0, at)] = [pair.slice(0, colon), pair.slice(colon + 1)];
}

function reachable() {
  return new Promise((resolve) => {
    const socket = net.connect({ host: URI.hostname, port: Number(URI.port || 5672) });
    const done = (ok) => { socket.destroy(); resolve(ok); };
    socket.setTimeout(3000, () => done(false));
    socket.once('connect', () => done(true));
    socket.once('error', () => done(false));
  });
}

class AmqpError extends Error {
  constructor(code, closed, text) {
    super(`${code} ${closed}: ${text}`);
    this.code = String(code);
    this.closed = closed;
    this.text = text;
  }
}

const tick = () => new Promise((resolve) => setImmediate(resolve));
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// ---- the connection the scenario lines share ----------------------------------------------------------------------------

const STATE = {
  conn: null, ch: null, confirm: false, connClosed: true, chClosed: true, connError: null, chError: null,
  user: decodeURIComponent(URI.username), password: decodeURIComponent(URI.password), vhost: null, returned: [],
};

function uriNow() {
  let base = `amqp://${encodeURIComponent(STATE.user)}:${encodeURIComponent(STATE.password)}@${URI.hostname}:${URI.port || 5672}`;
  if (STATE.vhost !== null) base += '/' + encodeURIComponent(STATE.vhost);
  return base;
}

function codeOf(err) {
  if (err && err.code !== undefined && /^\d+$/.test(String(err.code))) return String(err.code);
  const m = /\b(\d{3})\b/.exec((err && err.message) || '');
  return m ? m[1] : '0';
}

async function dropConnection() {
  const conn = STATE.conn;
  STATE.conn = null; STATE.ch = null; STATE.confirm = false; STATE.connClosed = true; STATE.chClosed = true;
  if (conn) { try { await conn.close(); } catch (e) { /* already gone */ } }
}

async function connection() {
  if (!STATE.conn || STATE.connClosed) {
    STATE.conn = null; STATE.ch = null; STATE.confirm = false;
    let conn;
    try {
      conn = await amqp.connect(uriNow(), { timeout: 10000 });
    } catch (e) {
      const text = e.message || String(e);
      if (/ACCESS_REFUSED|ACCESS-REFUSED|403|auth|PLAIN/i.test(text)) throw new AmqpError(403, 'connection', text);
      if (/NOT_ALLOWED|NOT-ALLOWED|530|vhost/i.test(text)) throw new AmqpError(530, 'connection', text);
      // amqplib does not decode a connection.close that answers connection.open ("Expected ConnectionOpenOk; got
      // <ConnectionClose ...>"), so its code is lost; the server refuses connection.open only for the virtual host
      // (530 NOT_ALLOWED), with RabbitMQ and with Taba alike.
      if (/Expected ConnectionOpenOk; got <ConnectionClose/.test(text)) throw new AmqpError(530, 'connection', text);
      throw e;
    }
    STATE.conn = conn; STATE.connClosed = false;
    STATE.connError = null;
    conn.on('error', (e) => { if (STATE.conn === conn) STATE.connError = e; });
    conn.on('close', (e) => { if (STATE.conn === conn) { STATE.connClosed = true; if (e) STATE.connError = e; } });
  }
  return STATE.conn;
}

async function openChannel(confirm) {
  const conn = await connection();
  const ch = confirm ? await conn.createConfirmChannel() : await conn.createChannel();
  ch.setMaxListeners(0);
  ch.on('error', (e) => { if (STATE.ch === ch) STATE.chError = e; });
  ch.on('close', () => { if (STATE.ch === ch) STATE.chClosed = true; });
  ch.on('return', (msg) => { if (STATE.ch === ch) STATE.returned.push(msg); });
  STATE.ch = ch; STATE.chClosed = false; STATE.chError = null; STATE.confirm = confirm;
  return ch;
}

async function channel() {
  await connection();
  if (!STATE.ch || STATE.chClosed) return openChannel(false);
  return STATE.ch;
}

// Runs fn and turns a channel or connection closed by the broker into an AmqpError.
async function amqpCall(fn) {
  try {
    return await fn();
  } catch (e) {
    if (e instanceof AmqpError) throw e;
    await tick(); await sleep(20);
    if (STATE.connClosed) {
      const cause = STATE.connError || e;
      STATE.ch = null; STATE.confirm = false;
      throw new AmqpError(codeOf(cause), 'connection', cause.message || String(cause));
    }
    if (STATE.chClosed || /channel/i.test(e.message || '')) {
      const cause = STATE.chError || e;
      STATE.ch = null; STATE.confirm = false; STATE.chClosed = true;
      throw new AmqpError(codeOf(cause), 'channel', cause.message || String(cause));
    }
    throw e;
  }
}

// A synchronous call after an asynchronous one (ack, nack, publish without confirms), so that a channel the broker closed in
// the meantime shows up on this line and not on the next one. It uses the channel of the call and never opens another: when
// the broker's close arrived first, channel() would open a new one, the check would work there and the error would be lost
// (KI-043).
async function barrier() {
  const ch = STATE.ch;
  if (!ch) { await channel(); return; }
  if (STATE.connClosed || STATE.chClosed) {
    await amqpCall(async () => { throw STATE.connError || STATE.chError || new Error('the channel is closed'); });
    return;
  }
  await amqpCall(async () => ch.checkExchange('amq.direct'));
}

// ---- the scenario language -------------------------------------------------------------------------------------------

const VARIABLE = /\{p\}|\{lang\}|\{prev\}|\$([A-Za-z0-9_]+)\.([A-Za-z0-9_]+)/g;

function expand(value, variables) {
  let out = '';
  let last = 0;
  value.replace(VARIABLE, (m, name, field, offset) => {
    out += decodeURIComponent(value.slice(last, offset));
    if (m === '{p}') out += ARGS.prefix;
    else if (m === '{lang}') out += ARGS.lang;
    else if (m === '{prev}') out += ARGS.prev || '';
    else { const v = (variables[name] || {})[field]; out += v === undefined ? '' : String(v); }
    last = offset + m.length;
    return m;
  });
  return out + decodeURIComponent(value.slice(last));
}

const EXPECT = /^([A-Za-z0-9_.-]+)(>=|<=|!=|=|~)(.*)$/;

function parseLine(text, variables) {
  const arrow = text.indexOf(' => ');
  const head = arrow >= 0 ? text.slice(0, arrow) : text;
  const tail = arrow >= 0 ? text.slice(arrow + 4) : '';
  const parts = head.split(/\s+/).filter(Boolean);
  const params = {};
  const raw = {};
  for (const part of parts.slice(1)) {
    const eq = part.indexOf('=');
    const k = eq >= 0 ? part.slice(0, eq) : part;
    const v = eq >= 0 ? part.slice(eq + 1) : '';
    raw[k] = v;
    params[k] = expand(v, variables);
  }
  const expects = tail.split(/\s+/).filter(Boolean).map((t) => {
    const m = EXPECT.exec(t);
    return [m[1], m[2], expand(m[3], variables)];
  });
  return { op: parts[0], params, raw, expects };
}

// A list parameter: split on the raw commas, then decode each item (so %2C is a comma inside an item).
const items = (raw, variables) => (raw ? raw.split(',').map((x) => expand(x, variables)) : []);

function check(result, expects) {
  for (const [key, op, want] of expects) {
    if (key === 'error') continue;
    const got = result[key] === undefined || result[key] === null ? '' : String(result[key]);
    let ok;
    if (op === '=' && want === '*') ok = got !== '';
    else if (op === '=') ok = got === want;
    else if (op === '!=') ok = got !== want;
    else if (op === '~') ok = got.includes(want);
    else if (op === '>=') ok = Number(got) >= Number(want);
    else ok = Number(got) <= Number(want);
    if (!ok) return `${key}${op}${want} but was '${got.slice(0, 200)}'`;
  }
  return null;
}

// ---- values: from the scenario to AMQP, from AMQP to the text the scenario compares ---------------------------------------

function fieldValue(type, text) {
  switch (type) {
    case 'str': return text;
    case 'int': return { '!': 'int', value: Number(text) };
    case 'long': return { '!': 'long', value: Number(text) };
    case 'bool': return text === 'true';
    case 'float': return { '!': 'double', value: Number(text) };
    case 'bytes': return Buffer.from(text, 'base64');
    case 'timestamp': return { '!': 'timestamp', value: Number(text) };
    case 'table': case 'array': return JSON.parse(text);
    default: throw new Error('unknown field type ' + type);
  }
}

function fieldTable(entries) {
  const out = {};
  for (const entry of entries) {
    const a = entry.indexOf(':');
    const b = entry.indexOf(':', a + 1);
    out[entry.slice(0, a)] = fieldValue(entry.slice(a + 1, b), entry.slice(b + 1));
  }
  return out;
}

function plain(value) {
  if (Buffer.isBuffer(value)) return 'b64:' + value.toString('base64');
  if (Array.isArray(value)) return value.map(plain);
  if (value && typeof value === 'object') {
    if ('!' in value && 'value' in value) return plain(value.value);
    const out = {};
    for (const k of Object.keys(value)) out[k] = plain(value[k]);
    return out;
  }
  return value;
}

function sortedJson(value) {
  if (Array.isArray(value)) return '[' + value.map(sortedJson).join(',') + ']';
  if (value && typeof value === 'object') {
    return '{' + Object.keys(value).sort().map((k) => JSON.stringify(k) + ':' + sortedJson(value[k])).join(',') + '}';
  }
  return JSON.stringify(value);
}

function render(value) {
  if (typeof value === 'boolean') return value ? 'true' : 'false';
  if (Buffer.isBuffer(value)) return 'b64:' + value.toString('base64');
  if (value && typeof value === 'object' && !Array.isArray(value) && '!' in value && 'value' in value) return render(value.value);
  if (value !== null && typeof value === 'object') return sortedJson(plain(value));
  return String(value);
}

const PROPS = ['contentEncoding', 'correlationId', 'replyTo', 'messageId', 'timestamp', 'type', 'appId', 'deliveryMode', 'priority', 'expiration', 'userId'];
const INT_PROPS = ['timestamp', 'deliveryMode', 'priority'];

function properties(p, raw, variables) {
  const out = {};
  if (p.contentType) out.contentType = p.contentType;
  for (const entry of items(raw.props || '', variables)) {
    const c = entry.indexOf(':');
    const name = entry.slice(0, c);
    const value = entry.slice(c + 1);
    out[name] = INT_PROPS.includes(name) ? Number(value) : value;
  }
  const headers = items(raw.headers || '', variables);
  if (headers.length) out.headers = fieldTable(headers);
  return out;
}

function messageFields(msg, result) {
  const f = msg.fields;
  const pr = msg.properties;
  result.empty = 'false';
  result.tag = f.deliveryTag;
  result.redelivered = f.redelivered ? 'true' : 'false';
  result.exchange = f.exchange;
  result.routingKey = f.routingKey;
  result.size = msg.content.length;
  result.body = msg.content.toString('utf8');
  result.bodyB64 = msg.content.toString('base64');
  result.contentType = pr.contentType || '';
  for (const name of PROPS) if (pr[name] !== undefined && pr[name] !== null) result['prop_' + name] = pr[name];
  const headers = pr.headers || {};
  // RabbitMQ.Client 7 with confirms marks each publish with a header of its own: the client's, not counted.
  result.headers = Object.keys(headers).filter((n) => n !== 'x-dotnet-pub-seq-no').length;
  for (const name of Object.keys(headers)) result['header_' + name] = render(headers[name]);
  const death = headers['x-death'];
  if (Array.isArray(death) && death.length) {
    const first = plain(death[0]);
    result.xdeathReason = render(first.reason === undefined ? '' : first.reason);
    result.xdeathQueue = render(first.queue === undefined ? '' : first.queue);
    result.xdeathCount = render(first.count === undefined ? '' : first.count);
  }
  return result;
}

// ---- the operations --------------------------------------------------------------------------------------------------------

const b = (p, key) => p[key] === 'true';
const nullIfEmpty = (o) => (Object.keys(o).length ? o : undefined);

const OPS = {
  async useCredentials(p) {
    await dropConnection();
    [STATE.user, STATE.password] = CREDS[p.name];
    STATE.vhost = p.vhost === undefined ? null : p.vhost;
    return {};
  },
  async closeChannel() {
    const ch = await channel();
    await amqpCall(() => ch.close());
    STATE.ch = null; STATE.confirm = false; STATE.chClosed = true;
    return {};
  },
  async closeConnection() {
    await connection();
    await dropConnection();
    return {};
  },
  async confirmSelect() {
    // amqplib has a separate confirm channel: the plain channel is replaced (no scenario holds deliveries across this line).
    await channel();
    if (!STATE.confirm) {
      const old = STATE.ch;
      STATE.ch = null;
      try { await old.close(); } catch (e) { /* gone */ }
      await amqpCall(() => openChannel(true));
    }
    return {};
  },
  async txSelect() { return txMethod(10); },
  async txCommit() { return txMethod(20); },
  async txRollback() { return txMethod(30); },
  async qos(p) {
    const ch = await channel();
    await amqpCall(() => ch.prefetch(Number(p.prefetch), b(p, 'global')));
    return {};
  },
  async declareQueue(p, raw, v) {
    const ch = await channel();
    const args = nullIfEmpty(fieldTable(items(raw.args || '', v)));
    const r = await amqpCall(() => (b(p, 'passive') ? ch.checkQueue(p.name || '')
      : ch.assertQueue(p.name || '', { durable: b(p, 'durable'), exclusive: b(p, 'exclusive'), autoDelete: b(p, 'autoDelete'), arguments: args })));
    return { queue: r.queue, messages: r.messageCount, consumers: r.consumerCount };
  },
  async deleteQueue(p) {
    const ch = await channel();
    const r = await amqpCall(() => ch.deleteQueue(p.queue, { ifUnused: b(p, 'ifUnused'), ifEmpty: b(p, 'ifEmpty') }));
    return { messages: r.messageCount };
  },
  async purgeQueue(p) {
    const ch = await channel();
    const r = await amqpCall(() => ch.purgeQueue(p.queue));
    return { messages: r.messageCount };
  },
  async declareExchange(p, raw, v) {
    const ch = await channel();
    const args = nullIfEmpty(fieldTable(items(raw.args || '', v)));
    await amqpCall(() => (b(p, 'passive') ? ch.checkExchange(p.name)
      : ch.assertExchange(p.name, p.type || 'direct', { durable: b(p, 'durable'), autoDelete: b(p, 'autoDelete'), internal: b(p, 'internal'), arguments: args })));
    return {};
  },
  async deleteExchange(p) {
    const ch = await channel();
    await amqpCall(() => ch.deleteExchange(p.name));
    return {};
  },
  async bindQueue(p, raw, v) {
    const ch = await channel();
    await amqpCall(() => ch.bindQueue(p.queue, p.exchange, p.key || '', nullIfEmpty(fieldTable(items(raw.args || '', v)))));
    return {};
  },
  async unbindQueue(p, raw, v) {
    const ch = await channel();
    await amqpCall(() => ch.unbindQueue(p.queue, p.exchange, p.key || '', nullIfEmpty(fieldTable(items(raw.args || '', v)))));
    return {};
  },
  async bindExchange(p) {
    const ch = await channel();
    await amqpCall(() => ch.bindExchange(p.destination, p.source, p.key || ''));
    return {};
  },
  async unbindExchange(p) {
    const ch = await channel();
    await amqpCall(() => ch.unbindExchange(p.destination, p.source, p.key || ''));
    return {};
  },
  async publish(p, raw, v) {
    const body = p.bodyB64 !== undefined ? Buffer.from(p.bodyB64, 'base64') : Buffer.from(p.body || '', 'utf8');
    return publishOne(p.exchange || '', p.key || '', body, properties(p, raw, v), b(p, 'mandatory'));
  },
  // An RPC with direct reply-to on one channel: the requester consumes amq.rabbitmq.reply-to (no ack) and publishes the
  // request; the server takes it from the queue and answers to its reply_to; the requester receives the answer.
  async directReply(p) {
    const ch = await channel();
    const inbox = () => {
      const box = { got: [], wake: null };
      box.take = (ms) => new Promise((resolve) => {
        if (box.got.length) { resolve(box.got.shift()); return; }
        const timer = setTimeout(() => { box.wake = null; resolve(null); }, ms);
        box.wake = () => { clearTimeout(timer); box.wake = null; resolve(box.got.shift()); };
      });
      box.add = (msg) => { if (msg) { box.got.push(msg); if (box.wake) box.wake(); } };
      return box;
    };
    const replies = inbox();
    const requests = inbox();
    const replyTag = await amqpCall(() => ch.consume('amq.rabbitmq.reply-to', replies.add, { noAck: true }));
    const requestTag = await amqpCall(() => ch.consume(p.queue, requests.add, { noAck: true }));
    ch.publish('', p.queue, Buffer.from(p.body || '', 'utf8'), { replyTo: 'amq.rabbitmq.reply-to', correlationId: 'rpc-1' });
    const got = await requests.take(10000);
    if (!got) throw new Error(`the request never reached ${p.queue}`);
    const replyTo = got.properties.replyTo || '';
    ch.publish('', replyTo, Buffer.concat([Buffer.from('re:'), got.content]), { correlationId: got.properties.correlationId });
    const r = { replyTo, reply: '', correlation: '' };
    const reply = await replies.take(10000);
    if (reply) {
      r.reply = reply.content.toString('utf8');
      r.correlation = reply.properties.correlationId || '';
    }
    if (STATE.ch === ch && !STATE.chClosed) {
      await amqpCall(() => ch.cancel(requestTag.consumerTag));
      await amqpCall(() => ch.cancel(replyTag.consumerTag));
    }
    return r;
  },
  async publishBig(p, raw, v) {
    return publishOne(p.exchange || '', p.key || '', Buffer.alloc(Number(p.size), 'x'), properties(p, raw, v), false);
  },
  async publishMany(p, raw, v) {
    let ok = 0;
    for (const body of items(raw.bodies, v)) {
      const r = await publishOne(p.exchange || '', p.key || '', Buffer.from(body, 'utf8'), properties(p, raw, v), false);
      if (r.confirmed === 'true') ok += 1;
    }
    return { ok };
  },
  async get(p) {
    const ch = await channel();
    const msg = await amqpCall(() => ch.get(p.queue, { noAck: b(p, 'noAck') }));
    if (!msg) return { empty: 'true' };
    const result = messageFields(msg, {});
    result.messageCount = msg.fields.messageCount;
    return result;
  },
  async consume(p, raw, v) {
    const args = nullIfEmpty(fieldTable(items(raw.args || '', v)));
    return consumed(await collect(p.queue, Number(p.count), Number(p.timeout), b(p, 'noAck'), args));
  },
  async drainAll(p) {
    const want = Number(p.count);
    const deadline = Date.now() + Number(p.timeout) * 1000;
    const got = [];
    while (got.length < want && Date.now() < deadline) {
      const batch = await collect(p.queue, want - got.length, Math.min(1, Math.max(0.1, (deadline - Date.now()) / 1000)), false);
      for (const m of batch) STATE.ch.ack(m);
      got.push(...batch);
    }
    await barrier();
    return consumed(got);
  },
  async ack(p) {
    const ch = await channel();
    await amqpCall(async () => ch.ack({ fields: { deliveryTag: Number(p.tag) } }, b(p, 'multiple')));
    await barrier();
    return {};
  },
  async ackAll(p, raw, v) {
    const tags = v[p.from.replace(/^\$/, '')]._tags;
    const ch = await channel();
    for (const tag of tags) ch.ack({ fields: { deliveryTag: tag } });
    await barrier();
    return { count: tags.length };
  },
  async nack(p) {
    const ch = await channel();
    await amqpCall(async () => ch.nack({ fields: { deliveryTag: Number(p.tag) } }, b(p, 'multiple'), p.requeue !== 'false'));
    await barrier();
    return {};
  },
  async reject(p) {
    const ch = await channel();
    await amqpCall(async () => ch.reject({ fields: { deliveryTag: Number(p.tag) } }, p.requeue !== 'false'));
    await barrier();
    return {};
  },
};

// amqplib has no transactions in its API: the method goes out as the protocol frame (tx is class 90; the answer is the
// next method id).
async function txMethod(method) {
  const ch = await channel();
  const before = STATE.returned.length;
  // The promise model has rpc(); the callback form of _rpc is the fallback. Calling _rpc without its callback would
  // return before the answer and hide the server's reply.
  const id = 90 * 65536 + method;
  await amqpCall(() => (typeof ch.rpc === 'function' ? ch.rpc(id, {}, id + 1)
    : new Promise((resolve, reject) => ch._rpc(id, {}, id + 1, (err, ok) => (err ? reject(err) : resolve(ok))))));
  if (STATE.returned.length === before) return { returned: 'false' };
  return { returned: 'true', replyCode: STATE.returned[STATE.returned.length - 1].fields.replyCode };
}

async function publishOne(exchange, key, body, props, mandatory) {
  const ch = await channel();
  const before = STATE.returned.length;
  const result = { returned: 'false' };
  if (STATE.confirm) {
    // A nack and a closed channel both reach the callback with an error: after it, the close (if any) decides.
    const outcome = await new Promise((resolve) => {
      ch.publish(exchange, key, body, { ...props, mandatory }, (err) => resolve(err || null));
    });
    if (outcome) await amqpCall(async () => { await tick(); await sleep(50); if (STATE.chClosed || STATE.connClosed) throw outcome; });
    result.confirmed = outcome ? 'false' : 'true';
  } else {
    ch.publish(exchange, key, body, { ...props, mandatory });
    result.confirmed = '';
    await barrier();
  }
  if (STATE.returned.length > before) {
    result.returned = 'true';
    result.replyCode = STATE.returned[STATE.returned.length - 1].fields.replyCode;
  }
  return result;
}

// Consumes until `count` deliveries arrive or `timeout` seconds pass; the consumer is cancelled at the end and the
// deliveries stay unacknowledged (RabbitMQ does not requeue what a cancelled consumer holds).
async function collect(queue, count, timeout, noAck, args) {
  const ch = await channel();
  const got = [];
  let wake = null;
  const r = await amqpCall(() => ch.consume(queue, (msg) => { if (msg) { got.push(msg); if (wake) wake(); } }, args ? { noAck, arguments: args } : { noAck }));
  const deadline = Date.now() + timeout * 1000;
  while (got.length < count && Date.now() < deadline && !STATE.chClosed) {
    await new Promise((resolve) => { wake = resolve; setTimeout(resolve, Math.min(200, Math.max(0, deadline - Date.now()))); });
    wake = null;
  }
  if (STATE.ch === ch && !STATE.chClosed) await amqpCall(() => ch.cancel(r.consumerTag));
  return got;
}

function consumed(got) {
  const result = {};
  const bodies = got.map((m) => m.content.toString('utf8'));
  result._tags = got.map((m) => m.fields.deliveryTag);
  result.lastTag = got.length ? Math.max(...result._tags) : '';
  if (got.length) messageFields(got[0], result);
  result.count = got.length;
  result.bodies = bodies.join(',');
  result.sorted = [...bodies].sort().join(',');
  return result;
}

const CONTROL = ['useCredentials'];

async function runFile(file, variables, unreachable) {
  const counts = { PASS: 0, FAIL: 0, CONNECT: 0 };
  const name = path.basename(file);
  const lines = fs.readFileSync(file, 'utf8').split('\n');
  for (let i = 0; i < lines.length; i += 1) {
    const text = lines[i].trim();
    if (!text || text.startsWith('#')) continue;
    let status = 'PASS';
    let detail = '';
    let op = text.split(/\s+/)[0];
    try {
      const parsed = parseLine(text, variables);
      op = parsed.op;
      const expected = (parsed.expects.find(([k]) => k === 'error') || [])[2];
      if (unreachable && !CONTROL.includes(op)) throw new Error('unreachable');
      if (!OPS[op]) throw new Error('unknown operation ' + op);
      try {
        const result = await OPS[op](parsed.params, parsed.raw, variables);
        if (expected !== undefined) { status = 'FAIL'; detail = `expected error ${expected} but the call worked`; }
        else { const problem = check(result, parsed.expects); if (problem) { status = 'FAIL'; detail = problem; } }
        if (parsed.params.as) variables[parsed.params.as] = result;
      } catch (e) {
        if (!(e instanceof AmqpError)) throw e;
        if (expected !== undefined && expected.split('|').includes(e.code)) {
          const problem = check({ closed: e.closed }, parsed.expects);
          if (problem) { status = 'FAIL'; detail = `error ${e.code}, but ${problem}`; }
        } else { status = 'FAIL'; detail = `error ${e.code} (${e.closed}): ${e.text.slice(0, 160)}`; }
      }
    } catch (e) {
      if (unreachable) { status = 'CONNECT'; detail = e.constructor.name; }
      else { status = 'FAIL'; detail = `${e.constructor.name}: ${String(e.message).slice(0, 200)}`; await dropConnection(); }
    }
    counts[status] += 1;
    console.log(`RESULT ${status} ${name}:${i + 1} ${op}${detail ? ' :: ' + detail : ''}`);
  }
  return counts;
}

(async () => {
  const unreachable = !(await reachable());
  const variables = {};
  const total = { PASS: 0, FAIL: 0, CONNECT: 0 };
  for (const file of ARGS.scenario) {
    const c = await runFile(file, variables, unreachable);
    for (const k of Object.keys(total)) total[k] += c[k];
  }
  await dropConnection();
  console.log(`SUMMARY lang=${ARGS.lang} variant=${ARGS.variant || ''} client=amqplib-${clientVersion} pass=${total.PASS} fail=${total.FAIL} connect=${total.CONNECT}`);
  process.exit(0);
})();
