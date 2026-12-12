// The REST side of the ecosystem contract (connectors/gateway-contract-broker/README.md, "Kafka Connect and Schema
// Registry"): what an operator does with a Schema Registry and a Kafka Connect cluster whose only Kafka is the target.
// Prints one `RESULT` line per check, as the drivers do. Each check waits for a state through the REST API (a safety
// net of WAIT_MS), never for a fixed time.
//
//   node check.js <phase>      phase: registry | connect | connect-again
//   env: SR_URL, CONNECT_URL, TOPIC (the topic of the connectors), INPUT (the file the source reads), OUTPUT (the sink's)

const WAIT_MS = Number(process.env.WAIT_MS || 180000);
const results = { pass: 0, fail: 0 };

function result(ok, name, detail) {
  results[ok ? 'pass' : 'fail'] += 1;
  console.log(`RESULT ${ok ? 'PASS' : 'FAIL'} ecosystem ${name}${ok || !detail ? '' : ' :: ' + detail}`);
}

async function call(method, url, body) {
  try {
    const r = await fetch(url, {
      method,
      // One media type: a list in Content-Type is a 400 of Jetty before the request reaches the service.
      headers: body === undefined ? { Accept: 'application/json' } : { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = await r.text();
    let json = null;
    try { json = JSON.parse(text); } catch { /* not JSON */ }
    return { status: r.status, json, text };
  } catch (e) {
    return { status: 0, json: null, text: String(e.message || e) };
  }
}

// Repeats `probe` until it says done (a state reached), or the safety net runs out: the last detail is the failure.
async function until(name, probe) {
  const deadline = Date.now() + WAIT_MS;
  let last = 'no answer';
  for (;;) {
    const { done, detail } = await probe();
    if (done) return result(true, name);
    last = detail;
    if (Date.now() >= deadline) return result(false, name, last);
    await new Promise((resolve) => setTimeout(resolve, 1000));
  }
}

async function registry() {
  const sr = process.env.SR_URL;
  const subject = `${process.env.TOPIC}-value`;
  await until('registry-ready', async () => {
    const r = await call('GET', `${sr}/subjects`);
    return { done: r.status === 200, detail: `${r.status} ${r.text.slice(0, 200)}` };
  });
  const v1 = { schema: JSON.stringify({ type: 'record', name: 'Order', fields: [{ name: 'id', type: 'string' }] }) };
  const v2 = {
    schema: JSON.stringify({
      type: 'record', name: 'Order',
      fields: [{ name: 'id', type: 'string' }, { name: 'note', type: ['null', 'string'], default: null }],
    }),
  };
  let first = null;
  await until('registry-register', async () => {
    const r = await call('POST', `${sr}/subjects/${subject}/versions`, v1);
    if (r.status === 200 && r.json && Number.isInteger(r.json.id)) first = r.json.id;
    return { done: first !== null, detail: `${r.status} ${r.text.slice(0, 200)}` };
  });
  // The same schema again is the same id; a compatible change is version 2; an incompatible one is refused (409).
  const again = await call('POST', `${sr}/subjects/${subject}/versions`, v1);
  result(again.status === 200 && again.json && again.json.id === first, 'registry-same-schema-same-id',
    `${again.status} ${again.text.slice(0, 200)}`);
  const second = await call('POST', `${sr}/subjects/${subject}/versions`, v2);
  result(second.status === 200 && second.json && Number.isInteger(second.json.id), 'registry-compatible-change',
    `${second.status} ${second.text.slice(0, 200)}`);
  const broken = await call('POST', `${sr}/subjects/${subject}/versions`,
    { schema: JSON.stringify({ type: 'record', name: 'Order', fields: [{ name: 'id', type: 'int' }] }) });
  result(broken.status === 409, 'registry-incompatible-change-refused', `${broken.status} ${broken.text.slice(0, 200)}`);
  const versions = await call('GET', `${sr}/subjects/${subject}/versions`);
  result(versions.status === 200 && JSON.stringify(versions.json) === '[1,2]', 'registry-versions',
    `${versions.status} ${versions.text.slice(0, 200)}`);
  const byId = await call('GET', `${sr}/schemas/ids/${first}`);
  result(byId.status === 200 && byId.json && byId.json.schema === v1.schema, 'registry-schema-by-id',
    `${byId.status} ${byId.text.slice(0, 200)}`);
}

async function running(connect, name) {
  const r = await call('GET', `${connect}/connectors/${name}/status`);
  const tasks = (r.json && r.json.tasks) || [];
  const ok = r.status === 200 && r.json.connector && r.json.connector.state === 'RUNNING'
    && tasks.length > 0 && tasks.every((t) => t.state === 'RUNNING');
  return { done: ok, detail: `${r.status} ${r.text.slice(0, 300)}` };
}

async function connect() {
  const url = process.env.CONNECT_URL;
  const topic = process.env.TOPIC;
  await until('connect-ready', async () => {
    const r = await call('GET', `${url}/connectors`);
    return { done: r.status === 200, detail: `${r.status} ${r.text.slice(0, 200)}` };
  });
  const source = {
    name: 'gb-file-source',
    config: {
      'connector.class': 'org.apache.kafka.connect.file.FileStreamSourceConnector',
      'tasks.max': '1', file: process.env.INPUT, topic,
      // The worker creates the topic (the targets do not create one automatically).
      'topic.creation.default.replication.factor': '1', 'topic.creation.default.partitions': '1',
    },
  };
  const sink = {
    name: 'gb-file-sink',
    config: {
      'connector.class': 'org.apache.kafka.connect.file.FileStreamSinkConnector',
      'tasks.max': '1', file: process.env.OUTPUT, topics: topic,
    },
  };
  for (const c of [source, sink]) {
    await until(`connect-create-${c.name}`, async () => {
      const r = await call('POST', `${url}/connectors`, c);
      // 409 while the group rebalances: the worker answers the request again a moment later.
      return { done: r.status === 201, detail: `${r.status} ${r.text.slice(0, 200)}` };
    });
  }
  for (const name of [source.name, sink.name]) await until(`connect-running-${name}`, () => running(url, name));
}

// After a restart of the worker: what it knows comes back from its compacted topics (configurations, offsets, status).
async function connectAgain() {
  const url = process.env.CONNECT_URL;
  await until('connect-again-connectors', async () => {
    const r = await call('GET', `${url}/connectors`);
    const names = Array.isArray(r.json) ? r.json.slice().sort() : [];
    return { done: JSON.stringify(names) === '["gb-file-sink","gb-file-source"]', detail: `${r.status} ${r.text.slice(0, 200)}` };
  });
  for (const name of ['gb-file-source', 'gb-file-sink']) await until(`connect-again-running-${name}`, () => running(url, name));
}

(async () => {
  const phase = process.argv[2];
  if (phase === 'registry') await registry();
  else if (phase === 'connect') await connect();
  else if (phase === 'connect-again') await connectAgain();
  else { console.error(`unknown phase ${phase}`); process.exit(2); }
  console.log(`SUMMARY ecosystem phase=${phase} pass=${results.pass} fail=${results.fail}`);
})();
