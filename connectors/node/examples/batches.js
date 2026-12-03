// connectors/node/examples/batches.js
const { TabaClient } = require('taba-client');

async function main() {
  const client = new TabaClient({ baseUrl: process.env.TABA_URL || 'http://localhost:8080', token: process.env.TABA_TOKEN });

  await client.createOrUpdateTopic({ name: 'readings', type: 'queue' });

  // Ten messages in one request; each item has its own result.
  const batch = [];
  for (let i = 1; i <= 10; i++) batch.push({ body: `reading-${i}`, contentType: 'text/plain; charset=utf-8' });
  const results = await client.publishBatch('readings', batch);
  console.log(`published ${results.filter((r) => r.ok).length} messages in one call`);

  let confirmed = 0;
  while (confirmed < 10) {
    const messages = await client.consume('readings', { maxMessages: 10, waitTime: 5 });
    if (messages.length === 0) continue;
    const acks = await client.ackBatch('readings', messages);  // one request for all of them
    confirmed += acks.filter((r) => r.ok).length;
    console.log(`confirmed ${messages.length} in one call`);
  }
  console.log(`all ${confirmed} confirmed`);
  client.close();
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
