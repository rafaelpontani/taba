// connectors/node/examples/pub-sub.js
const { TabaClient } = require('taba-client');

async function main() {
  const client = new TabaClient({ baseUrl: process.env.TABA_URL || 'http://localhost:8080', token: process.env.TABA_TOKEN });

  // One queue per system that wants the events, and a distributor that copies to every queue named "events-...".
  await client.createOrUpdateTopic({ name: 'events-billing', type: 'queue' });
  await client.createOrUpdateTopic({ name: 'events-shipping', type: 'queue' });
  await client.createOrUpdateTopic({ name: 'events', type: 'distributor', prefixes: ['events-'] });

  const published = await client.publishJson('events', { event: 'order-created', order: 9001 });
  console.log(`copied to ${published.matched} queues`);

  for (const queue of ['events-billing', 'events-shipping']) {
    for (const message of await client.consume(queue, { waitTime: 5 })) {
      console.log(`${queue} got ${message.bodyText}`);
      await client.ack(queue, message);
    }
  }
  client.close();
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
